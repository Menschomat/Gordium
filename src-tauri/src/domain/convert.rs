use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use lofty::prelude::{Accessor, ItemKey, TagExt, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{ItemValue, Tag, TagItem, TagType};
use serde::{Deserialize, Serialize};
use symphonia::core::audio::sample::Sample;
use symphonia::core::codecs::audio::{AudioDecoderOptions, CODEC_ID_NULL_AUDIO};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use super::audio::{
    is_id3_standard_format, read_track_metadata, relaxed_tag_parse_options,
    relaxed_tag_write_options,
};
use super::model::{TrackAvailability, TrackRecord};
use super::players;
use super::progress::ProgressReporter;

const DURATION_TOLERANCE_SECS: f64 = 0.5;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConversionTargetFormat {
    #[default]
    Aiff,
}

impl ConversionTargetFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Aiff => "aiff",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Aiff => "AIFF",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConversionPreviewAction {
    Convert,
    SkipAlreadyStandard,
    SkipUnavailable,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionPreviewItem {
    pub track_id: String,
    pub source_filename: String,
    pub source_format: String,
    pub target_format: String,
    pub output_path: Option<String>,
    pub non_standard_genres: Vec<String>,
    pub action: ConversionPreviewAction,
    pub estimated_bytes: u64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionPreview {
    pub target_format: ConversionTargetFormat,
    pub convert_count: usize,
    pub skip_already_standard_count: usize,
    pub skip_unavailable_count: usize,
    pub estimated_total_bytes: u64,
    pub lossy_warning_count: usize,
    pub items: Vec<ConversionPreviewItem>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConversionItemStatus {
    Verified,
    Failed,
    Canceled,
    Skipped,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionItemResult {
    pub track_id: String,
    pub source_filename: String,
    pub output_path: Option<String>,
    pub status: ConversionItemStatus,
    pub preserved_genres: Vec<String>,
    pub source_duration_secs: Option<f64>,
    pub output_duration_secs: Option<f64>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    pub message: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionReport {
    pub verified_count: usize,
    pub failed_count: usize,
    pub canceled_count: usize,
    pub skipped_count: usize,
    pub was_canceled: bool,
    pub items: Vec<ConversionItemResult>,
}

pub struct ConvertedTrackUpdate {
    pub track_id: String,
    pub new_canonical_path: String,
    pub new_filename: String,
    pub new_format: String,
    pub detected_container: Option<String>,
    pub extension_mismatch: bool,
    pub codec: Option<String>,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u16>,
    pub bitrate_kbps: Option<u32>,
    pub bitrate_kind: Option<String>,
    pub channels: Option<u16>,
    pub preserved_genres: Vec<String>,
    pub duration_secs: Option<f64>,
    pub file_size: u64,
    pub modified_ms: Option<u64>,
}

fn is_lossy_format(format: &str) -> bool {
    matches!(
        format.to_ascii_uppercase().as_str(),
        "MP3" | "M4A" | "AAC" | "OGG" | "OPUS"
    )
}

/// Determines whether a track is actually lossy by inspecting its probed codec
/// and container header before falling back to the filename extension.
fn is_lossy_track(track: &TrackRecord) -> bool {
    if let Some(codec) = track.codec.as_deref() {
        match codec.to_ascii_uppercase().as_str() {
            "PCM" | "FLAC" | "ALAC" => return false,
            "MP3" | "AAC" | "OGG" | "OPUS" => return true,
            _ => {}
        }
    }
    if let Some(container) = track.detected_container.as_deref() {
        match container.to_ascii_uppercase().as_str() {
            "WAV" | "AIFF" | "FLAC" => return false,
            "MP3" | "AAC" | "M4A" | "OGG" => return true,
            _ => {}
        }
    }
    is_lossy_format(&track.format)
}

fn resolve_in_place_target(
    source_path: &Path,
    target_ext: &str,
    used_in_batch: &mut HashSet<PathBuf>,
) -> (PathBuf, bool) {
    let parent = source_path.parent().unwrap_or_else(|| Path::new("."));
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("track");

    let initial = parent.join(format!("{stem}.{target_ext}"));
    if !initial.exists() && !used_in_batch.contains(&initial) {
        used_in_batch.insert(initial.clone());
        return (initial, false);
    }

    let mut counter = 2usize;
    loop {
        let candidate = parent.join(format!("{stem} ({counter}).{target_ext}"));
        if !candidate.exists() && !used_in_batch.contains(&candidate) {
            used_in_batch.insert(candidate.clone());
            return (candidate, true);
        }
        counter += 1;
    }
}

fn estimate_aiff_bytes(track: &TrackRecord) -> u64 {
    if let Some(secs) = track.duration_secs
        && secs > 0.0
    {
        return (secs * 176_400.0) as u64 + 4096;
    }
    track.file_size.saturating_add(4096)
}

pub fn build_conversion_preview(
    track_ids: &[String],
    target_format: ConversionTargetFormat,
    for_player_id: Option<&str>,
    tracks: &[TrackRecord],
) -> ConversionPreview {
    let selected: HashSet<&str> = track_ids.iter().map(String::as_str).collect();
    let target_ext = target_format.extension();
    let target_label = target_format.label();
    let mut used_in_batch = HashSet::new();
    let player_profile = for_player_id.and_then(|pid| {
        players::built_in_profiles()
            .into_iter()
            .find(|p| p.id == pid)
    });

    let mut items = Vec::new();
    let mut convert_count = 0usize;
    let mut skip_already_standard_count = 0usize;
    let mut skip_unavailable_count = 0usize;
    let mut estimated_total_bytes = 0u64;
    let mut lossy_warning_count = 0usize;

    for track in tracks {
        if !selected.is_empty() && !selected.contains(track.id.as_str()) {
            continue;
        }
        // When no specific IDs are passed, preview only non-standard (locked) tracks.
        if selected.is_empty() && is_id3_standard_format(&track.format) {
            continue;
        }

        let player_incompatible = player_profile
            .as_ref()
            .and_then(|prof| players::evaluate_track_with_profile(track, prof).ok())
            .is_some_and(|r| r.verdict == players::CompatibilityVerdict::Incompatible);

        if is_id3_standard_format(&track.format)
            && !player_incompatible
            && !track.extension_mismatch
        {
            skip_already_standard_count += 1;
            items.push(ConversionPreviewItem {
                track_id: track.id.clone(),
                source_filename: track.filename.clone(),
                source_format: track.format.clone(),
                target_format: target_label.to_owned(),
                output_path: None,
                non_standard_genres: track.original_genres.clone(),
                action: ConversionPreviewAction::SkipAlreadyStandard,
                estimated_bytes: 0,
                warnings: vec![format!(
                    "{} already supports standard embedded tags — no conversion needed.",
                    track.format
                )],
            });
            continue;
        }

        if track.availability != TrackAvailability::Available
            || !Path::new(&track.canonical_path).exists()
        {
            skip_unavailable_count += 1;
            items.push(ConversionPreviewItem {
                track_id: track.id.clone(),
                source_filename: track.filename.clone(),
                source_format: track.format.clone(),
                target_format: target_label.to_owned(),
                output_path: None,
                non_standard_genres: track.original_genres.clone(),
                action: ConversionPreviewAction::SkipUnavailable,
                estimated_bytes: 0,
                warnings: vec!["Source file is offline or unreadable.".to_owned()],
            });
            continue;
        }

        let mut warnings = Vec::new();
        let actual_format = track.detected_container.as_deref().unwrap_or(&track.format);
        let lossy = is_lossy_track(track);
        if lossy {
            lossy_warning_count += 1;
            warnings.push(format!(
                "Lossy source ({actual_format}): converting to {target_label} does not restore lost audio quality."
            ));
        } else if track.extension_mismatch {
            warnings.push(format!(
                "Extension mismatch: file is actually {actual_format} misnamed as {} — converting to {target_label} fixes the container and extension losslessly.",
                track.format
            ));
        }
        let preview_source_format = if track.extension_mismatch {
            actual_format.to_owned()
        } else {
            track.format.clone()
        };

        let source_path = Path::new(&track.canonical_path);
        let source_ext = source_path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        let (output_path, had_collision) =
            if player_incompatible && matches!(source_ext.as_deref(), Some("aiff" | "aif")) {
                // True in-place replacement when resampling an already-AIFF file.
                (source_path.to_path_buf(), false)
            } else {
                resolve_in_place_target(source_path, target_ext, &mut used_in_batch)
            };
        if let (Some(pid), Some(src_sr)) = (for_player_id, track.sample_rate_hz)
            && let Some(dst_sr) = players::compatible_pcm_sample_rate(pid, src_sr)
            && dst_sr != src_sr
        {
            warnings.push(format!(
                "Resamples {:.1} kHz → {:.1} kHz (linear-phase sinc filter + peak protection + TPDF dither).",
                src_sr as f64 / 1000.0,
                dst_sr as f64 / 1000.0
            ));
        }
        if had_collision {
            warnings.push(format!(
                "A file with that name already exists — will save as {}.",
                output_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unique filename")
            ));
        }

        let est = estimate_aiff_bytes(track);
        estimated_total_bytes = estimated_total_bytes.saturating_add(est);
        convert_count += 1;

        items.push(ConversionPreviewItem {
            track_id: track.id.clone(),
            source_filename: track.filename.clone(),
            source_format: preview_source_format,
            target_format: target_label.to_owned(),
            output_path: Some(output_path.to_string_lossy().into_owned()),
            non_standard_genres: track.original_genres.clone(),
            action: ConversionPreviewAction::Convert,
            estimated_bytes: est,
            warnings,
        });
    }

    ConversionPreview {
        target_format,
        convert_count,
        skip_already_standard_count,
        skip_unavailable_count,
        estimated_total_bytes,
        lossy_warning_count,
        items,
    }
}

fn u32_to_aiff_extended(sample_rate: u32) -> [u8; 10] {
    match sample_rate {
        44_100 => [0x40, 0x0e, 0xac, 0x44, 0, 0, 0, 0, 0, 0],
        48_000 => [0x40, 0x0e, 0xbb, 0x80, 0, 0, 0, 0, 0, 0],
        88_200 => [0x40, 0x0f, 0xac, 0x44, 0, 0, 0, 0, 0, 0],
        96_000 => [0x40, 0x0f, 0xbb, 0x80, 0, 0, 0, 0, 0, 0],
        22_050 => [0x40, 0x0d, 0xac, 0x44, 0, 0, 0, 0, 0, 0],
        16_000 => [0x40, 0x0c, 0xfa, 0x00, 0, 0, 0, 0, 0, 0],
        _ => {
            let mut val = sample_rate as f64;
            if val <= 0.0 {
                return [0; 10];
            }
            let mut exp: i32 = 16383 + 63;
            while val < (1u64 << 63) as f64 {
                val *= 2.0;
                exp -= 1;
            }
            let mantissa = val as u64;
            let mut out = [0u8; 10];
            let exp_bytes = (exp as u16).to_be_bytes();
            out[0] = exp_bytes[0];
            out[1] = exp_bytes[1];
            out[2..10].copy_from_slice(&mantissa.to_be_bytes());
            out
        }
    }
}

enum TranscodeError {
    Canceled,
    Failed(String),
}

impl From<String> for TranscodeError {
    fn from(value: String) -> Self {
        Self::Failed(value)
    }
}

struct DecodedAudioMeta {
    sample_rate: u32,
    channels: u16,
    duration_secs: f64,
}

fn write_aiff_16bit_header<W: Write + Seek>(
    out_file: &mut W,
    sample_rate: u32,
    channels: u16,
    total_frames_u32: u32,
    sound_data_u32: u32,
) -> Result<(), String> {
    let comm_chunk_size = 18u32;
    let ssnd_chunk_size = 8u32
        .checked_add(sound_data_u32)
        .ok_or_else(|| "Decoded audio exceeds the 4 GB AIFF container limit.".to_owned())?;
    let pad = u32::from(sound_data_u32 % 2 == 1);
    let form_size = 4u32
        .checked_add(8 + comm_chunk_size)
        .and_then(|v| v.checked_add(8 + ssnd_chunk_size + pad))
        .ok_or_else(|| "Decoded audio exceeds the 4 GB AIFF container limit.".to_owned())?;

    out_file
        .seek(SeekFrom::Start(0))
        .and_then(|_| out_file.write_all(b"FORM"))
        .and_then(|_| out_file.write_all(&form_size.to_be_bytes()))
        .and_then(|_| out_file.write_all(b"AIFF"))
        .and_then(|_| out_file.write_all(b"COMM"))
        .and_then(|_| out_file.write_all(&comm_chunk_size.to_be_bytes()))
        .and_then(|_| out_file.write_all(&channels.to_be_bytes()))
        .and_then(|_| out_file.write_all(&total_frames_u32.to_be_bytes()))
        .and_then(|_| out_file.write_all(&16u16.to_be_bytes()))
        .and_then(|_| out_file.write_all(&u32_to_aiff_extended(sample_rate)))
        .and_then(|_| out_file.write_all(b"SSND"))
        .and_then(|_| out_file.write_all(&ssnd_chunk_size.to_be_bytes()))
        .and_then(|_| out_file.write_all(&0u32.to_be_bytes()))
        .and_then(|_| out_file.write_all(&0u32.to_be_bytes()))
        .and_then(|_| out_file.flush())
        .map_err(|e| format!("Failed to write AIFF header: {e}"))
}

fn blackman_harris_window(i: usize, len: usize) -> f64 {
    let n = (len.saturating_sub(1)) as f64;
    if n <= 0.0 {
        return 1.0;
    }
    let w = 2.0 * std::f64::consts::PI * (i as f64) / n;
    0.35875 - 0.48829 * w.cos() + 0.14128 * (2.0 * w).cos() - 0.01168 * (3.0 * w).cos()
}

fn build_lowpass_sinc_kernel(ratio: f64, taps: usize) -> Vec<f64> {
    let half = (taps / 2) as isize;
    // Slight guard below Nyquist prevents aliasing while keeping treble flat.
    let cutoff = 0.455 * ratio.min(1.0);
    let mut kernel = Vec::with_capacity(taps);
    let mut sum = 0.0f64;
    for i in 0..taps {
        let x = i as isize - half;
        let sinc = if x == 0 {
            2.0 * cutoff
        } else {
            let arg = std::f64::consts::PI * x as f64;
            (2.0 * cutoff * arg).sin() / arg
        };
        let coeff = sinc * blackman_harris_window(i, taps);
        kernel.push(coeff);
        sum += coeff;
    }
    if sum.abs() > 1e-12 {
        for c in &mut kernel {
            *c /= sum;
        }
    }
    kernel
}

fn resample_interleaved_f64(
    input: &[f32],
    channels: usize,
    src_rate: u32,
    dst_rate: u32,
) -> Vec<f64> {
    let src_frames = input.len() / channels;
    if src_frames == 0 || channels == 0 || src_rate == 0 || dst_rate == 0 {
        return Vec::new();
    }
    let ratio = dst_rate as f64 / src_rate as f64;
    let dst_frames = ((src_frames as f64) * ratio).round().max(1.0) as usize;
    let exact_2x_down = src_rate == dst_rate.saturating_mul(2);
    let taps = if exact_2x_down { 63usize } else { 33usize };
    let half = (taps / 2) as isize;
    let kernel = build_lowpass_sinc_kernel(ratio, taps);

    let mut output = vec![0.0f64; dst_frames * channels];
    for df in 0..dst_frames {
        let center_f = (df as f64) / ratio;
        let center = if exact_2x_down {
            df * 2
        } else {
            center_f.round() as usize
        };
        let base_out = df * channels;
        for (k_idx, &coeff) in kernel.iter().enumerate() {
            let src_idx = center as isize + k_idx as isize - half;
            let clamped = src_idx.clamp(0, (src_frames - 1) as isize) as usize;
            let base_in = clamped * channels;
            for ch in 0..channels {
                output[base_out + ch] += (input[base_in + ch] as f64) * coeff;
            }
        }
    }
    output
}

fn next_tpdf_dither(state: &mut u64) -> f64 {
    let mut step = || -> f64 {
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *state = x;
        (x as f64) / (u64::MAX as f64)
    };
    (step() - step()) / 32_768.0
}

fn transcode_to_aiff(
    source_path: &Path,
    temp_path: &Path,
    target_sample_rate: Option<u32>,
    cancel_flag: &AtomicBool,
) -> Result<DecodedAudioMeta, TranscodeError> {
    let file = File::open(source_path).map_err(|e| format!("Unable to open source file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = source_path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or corrupted source audio: {e}"))?;

    let track = format
        .tracks()
        .iter()
        .find(|t| {
            t.codec_params
                .as_ref()
                .and_then(|cp| cp.audio())
                .is_some_and(|a| a.codec != CODEC_ID_NULL_AUDIO)
        })
        .ok_or_else(|| "No decodable audio track found.".to_owned())?;

    let audio_params = track
        .codec_params
        .as_ref()
        .and_then(|cp| cp.audio())
        .ok_or_else(|| "No decodable audio track found.".to_owned())?;

    let track_id = track.id;
    let src_sample_rate = audio_params.sample_rate.unwrap_or(44_100).max(1);
    let mut channels = audio_params
        .channels
        .as_ref()
        .map(|c| c.count() as u16)
        .unwrap_or(0);
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(audio_params, &AudioDecoderOptions::default())
        .map_err(|e| format!("Unable to initialize decoder: {e}"))?;

    let needs_resample = target_sample_rate.is_some_and(|dst| dst != src_sample_rate);
    let dst_sample_rate = target_sample_rate.unwrap_or(src_sample_rate).max(1);

    if needs_resample {
        let mut decoded_f32: Vec<f32> = Vec::new();
        let mut sample_buf: Vec<f32> = Vec::new();
        loop {
            if cancel_flag.load(Ordering::Relaxed) {
                return Err(TranscodeError::Canceled);
            }
            let packet = match format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => break,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    break;
                }
                Err(SymphoniaError::ResetRequired) => {
                    decoder.reset();
                    continue;
                }
                Err(err) => return Err(TranscodeError::Failed(format!("Decode error: {err}"))),
            };
            if packet.track_id != track_id {
                continue;
            }
            let decoded = match decoder.decode(&packet) {
                Ok(buf) => buf,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(err) => {
                    return Err(TranscodeError::Failed(format!(
                        "Audio decode failed: {err}"
                    )));
                }
            };
            if channels == 0 {
                channels = decoded.spec().channels().count().max(1) as u16;
            }
            let frames = decoded.frames();
            if frames == 0 {
                continue;
            }
            sample_buf.resize(decoded.samples_interleaved(), f32::MID);
            decoded.copy_to_slice_interleaved(&mut sample_buf);
            decoded_f32.extend_from_slice(&sample_buf);
        }

        if decoded_f32.is_empty() || channels == 0 {
            return Err(TranscodeError::Failed(
                "Source file decoded zero audio frames.".to_owned(),
            ));
        }

        let mut resampled = resample_interleaved_f64(
            &decoded_f32,
            channels as usize,
            src_sample_rate,
            dst_sample_rate,
        );
        // Inter-sample peak protection: apply transparent gain trim only if a hot master exceeds 0 dBFS.
        let peak = resampled.iter().fold(0.0f64, |m, &s| m.max(s.abs()));
        if peak > 0.9999 {
            let gain = 0.9885 / peak;
            for s in &mut resampled {
                *s *= gain;
            }
        }

        let total_frames = (resampled.len() / channels as usize) as u64;
        let sound_data_bytes = (resampled.len() as u64) * 2;
        let sound_data_u32 = u32::try_from(sound_data_bytes).map_err(|_| {
            TranscodeError::Failed(
                "Resampled audio exceeds the 4 GB AIFF container limit.".to_owned(),
            )
        })?;
        let total_frames_u32 = u32::try_from(total_frames).map_err(|_| {
            TranscodeError::Failed(
                "Resampled frame count exceeds the AIFF container limit.".to_owned(),
            )
        })?;
        let pad = u32::from(sound_data_u32 % 2 == 1);

        let out_file = File::create(temp_path)
            .map_err(|e| format!("Failed to create temporary AIFF file: {e}"))?;
        let mut out = BufWriter::new(out_file);
        out.write_all(&[0u8; 54])
            .map_err(|e| format!("Failed to initialize temporary AIFF file: {e}"))?;

        let mut rng_state = 0x9E37_79B9_7F4A_7C15u64;
        for sample in resampled {
            let dithered = (sample + next_tpdf_dither(&mut rng_state)).clamp(-1.0, 1.0);
            let q = (dithered * 32_767.0).round() as i16;
            out.write_all(&q.to_be_bytes())
                .map_err(|e| format!("Failed to write AIFF audio data: {e}"))?;
        }
        if pad == 1 {
            out.write_all(&[0u8])
                .map_err(|e| format!("Failed to write AIFF pad byte: {e}"))?;
        }
        out.flush()
            .map_err(|e| format!("Failed to flush AIFF output: {e}"))?;
        let mut out_file = out
            .into_inner()
            .map_err(|e| format!("Failed to finalize AIFF output buffer: {e}"))?;
        write_aiff_16bit_header(
            &mut out_file,
            dst_sample_rate,
            channels,
            total_frames_u32,
            sound_data_u32,
        )?;

        return Ok(DecodedAudioMeta {
            sample_rate: dst_sample_rate,
            channels,
            duration_secs: total_frames as f64 / dst_sample_rate as f64,
        });
    }

    let sample_rate = src_sample_rate;

    let out_file = File::create(temp_path)
        .map_err(|e| format!("Failed to create temporary AIFF file: {e}"))?;
    let mut out = BufWriter::new(out_file);
    // Reserve the 54-byte AIFF header (FORM + AIFF + COMM + SSND prefix) and patch it at EOF.
    out.write_all(&[0u8; 54])
        .map_err(|e| format!("Failed to initialize temporary AIFF file: {e}"))?;

    let mut sound_data_bytes: u64 = 0;
    let mut total_frames: u64 = 0;
    let mut sample_buf: Vec<i16> = Vec::new();

    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(TranscodeError::Canceled);
        }
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(err) => return Err(TranscodeError::Failed(format!("Decode error: {err}"))),
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => {
                return Err(TranscodeError::Failed(format!(
                    "Audio decode failed: {err}"
                )));
            }
        };
        if channels == 0 {
            channels = decoded.spec().channels().count().max(1) as u16;
        }
        let frames = decoded.frames();
        if frames == 0 {
            continue;
        }
        sample_buf.resize(decoded.samples_interleaved(), i16::MID);
        decoded.copy_to_slice_interleaved(&mut sample_buf);
        for &sample in &sample_buf {
            out.write_all(&sample.to_be_bytes())
                .map_err(|e| format!("Failed to write AIFF audio data: {e}"))?;
        }
        sound_data_bytes = sound_data_bytes.saturating_add((sample_buf.len() as u64) * 2);
        total_frames += frames as u64;
    }

    if total_frames == 0 || channels == 0 {
        return Err(TranscodeError::Failed(
            "Source file decoded zero audio frames.".to_owned(),
        ));
    }

    let sound_data_u32 = u32::try_from(sound_data_bytes).map_err(|_| {
        TranscodeError::Failed("Decoded audio exceeds the 4 GB AIFF container limit.".to_owned())
    })?;
    let total_frames_u32 = u32::try_from(total_frames).map_err(|_| {
        TranscodeError::Failed("Decoded frame count exceeds the AIFF container limit.".to_owned())
    })?;
    let comm_chunk_size = 18u32;
    let ssnd_chunk_size = 8u32.checked_add(sound_data_u32).ok_or_else(|| {
        TranscodeError::Failed("Decoded audio exceeds the 4 GB AIFF container limit.".to_owned())
    })?;
    let pad = u32::from(sound_data_u32 % 2 == 1);
    let form_size = 4u32
        .checked_add(8 + comm_chunk_size)
        .and_then(|v| v.checked_add(8 + ssnd_chunk_size + pad))
        .ok_or_else(|| {
            TranscodeError::Failed(
                "Decoded audio exceeds the 4 GB AIFF container limit.".to_owned(),
            )
        })?;

    if pad == 1 {
        out.write_all(&[0u8])
            .map_err(|e| format!("Failed to write AIFF pad byte: {e}"))?;
    }
    out.flush()
        .map_err(|e| format!("Failed to flush AIFF output: {e}"))?;
    let mut out_file = out
        .into_inner()
        .map_err(|e| format!("Failed to finalize AIFF output buffer: {e}"))?;
    out_file
        .seek(SeekFrom::Start(0))
        .and_then(|_| out_file.write_all(b"FORM"))
        .and_then(|_| out_file.write_all(&form_size.to_be_bytes()))
        .and_then(|_| out_file.write_all(b"AIFF"))
        .and_then(|_| out_file.write_all(b"COMM"))
        .and_then(|_| out_file.write_all(&comm_chunk_size.to_be_bytes()))
        .and_then(|_| out_file.write_all(&channels.to_be_bytes()))
        .and_then(|_| out_file.write_all(&total_frames_u32.to_be_bytes()))
        .and_then(|_| out_file.write_all(&16u16.to_be_bytes()))
        .and_then(|_| out_file.write_all(&u32_to_aiff_extended(sample_rate)))
        .and_then(|_| out_file.write_all(b"SSND"))
        .and_then(|_| out_file.write_all(&ssnd_chunk_size.to_be_bytes()))
        .and_then(|_| out_file.write_all(&0u32.to_be_bytes()))
        .and_then(|_| out_file.write_all(&0u32.to_be_bytes()))
        .and_then(|_| out_file.flush())
        .map_err(|e| format!("Failed to write AIFF header: {e}"))?;

    Ok(DecodedAudioMeta {
        sample_rate,
        channels,
        duration_secs: total_frames as f64 / sample_rate as f64,
    })
}

fn copy_metadata_to_aiff(
    source_path: &Path,
    output_path: &Path,
    fallback_genres: &[String],
) -> Result<Vec<String>, String> {
    let mut source_title = None;
    let mut source_artist = None;
    let mut source_album = None;
    let mut source_year = None;
    let mut source_picture = None;
    let mut genres: Vec<String> = fallback_genres.to_vec();

    if let Ok(probe) = Probe::open(source_path)
        && let Ok(tagged) = probe.options(relaxed_tag_parse_options(false)).read()
        && let Some(primary) = tagged.primary_tag().or_else(|| tagged.first_tag())
    {
        source_title = primary.title().map(|s| s.into_owned());
        source_artist = primary.artist().map(|s| s.into_owned());
        source_album = primary.album().map(|s| s.into_owned());
        source_year = primary.date().map(|ts| u32::from(ts.year));
        source_picture = primary.pictures().first().cloned();
        if genres.is_empty() {
            for item in primary.get_strings(ItemKey::Genre) {
                let trimmed = item.trim();
                if !trimmed.is_empty() && !genres.contains(&trimmed.to_owned()) {
                    genres.push(trimmed.to_owned());
                }
            }
        }
    }

    let mut target = Probe::open(output_path)
        .map_err(|e| format!("Failed to reopen AIFF for tagging: {e}"))?
        .options(relaxed_tag_parse_options(false))
        .read()
        .map_err(|e| format!("Failed to parse AIFF for tagging: {e}"))?;

    if target.tag(TagType::Id3v2).is_none() {
        target.insert_tag(Tag::new(TagType::Id3v2));
    }
    let tag = target
        .tag_mut(TagType::Id3v2)
        .ok_or_else(|| "Unable to create ID3v2 tag on AIFF file.".to_owned())?;

    if let Some(t) = source_title.filter(|s| !s.trim().is_empty()) {
        tag.set_title(t);
    }
    if let Some(a) = source_artist.filter(|s| !s.trim().is_empty()) {
        tag.set_artist(a);
    }
    if let Some(al) = source_album.filter(|s| !s.trim().is_empty()) {
        tag.set_album(al);
    }
    if let Some(y) = source_year
        && let Ok(yr) = u16::try_from(y)
    {
        tag.set_date(lofty::tag::items::Timestamp {
            year: yr,
            ..Default::default()
        });
    }
    for g in &genres {
        let trimmed = g.trim();
        if !trimmed.is_empty() {
            tag.push_unchecked(TagItem::new(
                ItemKey::Genre,
                ItemValue::Text(trimmed.to_owned()),
            ));
        }
    }
    if let Some(pic) = source_picture {
        tag.push_picture(pic);
    }

    tag.save_to_path(output_path, relaxed_tag_write_options())
        .map_err(|e| format!("Failed to write ID3v2 tags to AIFF file: {e}"))?;

    Ok(genres)
}

#[cfg(test)]
pub fn execute_in_place_conversion(
    track_ids: &[String],
    target_format: ConversionTargetFormat,
    for_player_id: Option<&str>,
    tracks: &[TrackRecord],
    cancel_flag: &AtomicBool,
) -> (ConversionReport, Vec<ConvertedTrackUpdate>) {
    execute_in_place_conversion_with_progress(
        track_ids,
        target_format,
        for_player_id,
        tracks,
        cancel_flag,
        &ProgressReporter::noop(),
    )
}

pub fn execute_in_place_conversion_with_progress(
    track_ids: &[String],
    target_format: ConversionTargetFormat,
    for_player_id: Option<&str>,
    tracks: &[TrackRecord],
    cancel_flag: &AtomicBool,
    progress: &ProgressReporter,
) -> (ConversionReport, Vec<ConvertedTrackUpdate>) {
    cancel_flag.store(false, Ordering::Relaxed);
    let preview = build_conversion_preview(track_ids, target_format, for_player_id, tracks);
    let total = preview.items.len();
    progress.start(Some(total), Some("Preparing conversion…".to_owned()));
    let track_by_id: std::collections::HashMap<&str, &TrackRecord> =
        tracks.iter().map(|t| (t.id.as_str(), t)).collect();

    let mut items = Vec::new();
    let mut updates = Vec::new();
    let mut verified_count = 0usize;
    let mut failed_count = 0usize;
    let mut canceled_count = 0usize;
    let mut skipped_count = 0usize;
    let mut was_canceled = false;

    for (idx, item) in preview.items.into_iter().enumerate() {
        progress.advance(idx, Some(total), Some(item.source_filename.clone()));
        if cancel_flag.load(Ordering::Relaxed) {
            was_canceled = true;
            canceled_count += 1;
            items.push(ConversionItemResult {
                track_id: item.track_id,
                source_filename: item.source_filename,
                output_path: None,
                status: ConversionItemStatus::Canceled,
                preserved_genres: Vec::new(),
                source_duration_secs: None,
                output_duration_secs: None,
                sample_rate: None,
                channels: None,
                message: "Canceled before starting.".to_owned(),
                warnings: item.warnings,
            });
            continue;
        }

        match item.action {
            ConversionPreviewAction::SkipAlreadyStandard
            | ConversionPreviewAction::SkipUnavailable => {
                skipped_count += 1;
                items.push(ConversionItemResult {
                    track_id: item.track_id,
                    source_filename: item.source_filename,
                    output_path: None,
                    status: ConversionItemStatus::Skipped,
                    preserved_genres: Vec::new(),
                    source_duration_secs: None,
                    output_duration_secs: None,
                    sample_rate: None,
                    channels: None,
                    message: item
                        .warnings
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "Skipped.".to_owned()),
                    warnings: item.warnings,
                });
            }
            ConversionPreviewAction::Convert => {
                let Some(track) = track_by_id.get(item.track_id.as_str()).copied() else {
                    failed_count += 1;
                    continue;
                };
                let Some(ref out_str) = item.output_path else {
                    failed_count += 1;
                    continue;
                };
                let out_path = PathBuf::from(out_str);
                let source_path = Path::new(&track.canonical_path);
                let temp_name = format!(
                    ".gordium-part-{}",
                    out_path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("output.aiff")
                );
                let temp_path = out_path.with_file_name(temp_name);

                let target_sample_rate = for_player_id.and_then(|pid| {
                    track
                        .sample_rate_hz
                        .and_then(|sr| players::compatible_pcm_sample_rate(pid, sr))
                });
                let meta = match transcode_to_aiff(
                    source_path,
                    &temp_path,
                    target_sample_rate,
                    cancel_flag,
                ) {
                    Ok(m) => m,
                    Err(TranscodeError::Canceled) => {
                        let _ = fs::remove_file(&temp_path);
                        was_canceled = true;
                        canceled_count += 1;
                        items.push(ConversionItemResult {
                            track_id: item.track_id,
                            source_filename: item.source_filename,
                            output_path: None,
                            status: ConversionItemStatus::Canceled,
                            preserved_genres: Vec::new(),
                            source_duration_secs: track.duration_secs,
                            output_duration_secs: None,
                            sample_rate: None,
                            channels: None,
                            message: "Canceled mid-conversion; temporary file removed.".to_owned(),
                            warnings: item.warnings,
                        });
                        continue;
                    }
                    Err(TranscodeError::Failed(err)) => {
                        let _ = fs::remove_file(&temp_path);
                        failed_count += 1;
                        items.push(ConversionItemResult {
                            track_id: item.track_id,
                            source_filename: item.source_filename,
                            output_path: None,
                            status: ConversionItemStatus::Failed,
                            preserved_genres: Vec::new(),
                            source_duration_secs: track.duration_secs,
                            output_duration_secs: None,
                            sample_rate: None,
                            channels: None,
                            message: err,
                            warnings: item.warnings,
                        });
                        continue;
                    }
                };

                let preserved_genres =
                    match copy_metadata_to_aiff(source_path, &temp_path, &track.original_genres) {
                        Ok(g) => g,
                        Err(err) => {
                            let _ = fs::remove_file(&temp_path);
                            failed_count += 1;
                            items.push(ConversionItemResult {
                                track_id: item.track_id,
                                source_filename: item.source_filename,
                                output_path: None,
                                status: ConversionItemStatus::Failed,
                                preserved_genres: Vec::new(),
                                source_duration_secs: track.duration_secs,
                                output_duration_secs: Some(meta.duration_secs),
                                sample_rate: Some(meta.sample_rate),
                                channels: Some(meta.channels),
                                message: err,
                                warnings: item.warnings,
                            });
                            continue;
                        }
                    };

                // Independently reopen & verify temp file before renaming or removing source.
                let probed = read_track_metadata(&temp_path);
                let duration_ok = match (track.duration_secs, probed.duration_secs) {
                    (Some(src), Some(out)) => (src - out).abs() <= DURATION_TOLERANCE_SECS,
                    _ => true,
                };
                if probed.availability != TrackAvailability::Available || !duration_ok {
                    let _ = fs::remove_file(&temp_path);
                    failed_count += 1;
                    items.push(ConversionItemResult {
                        track_id: item.track_id,
                        source_filename: item.source_filename,
                        output_path: None,
                        status: ConversionItemStatus::Failed,
                        preserved_genres: Vec::new(),
                        source_duration_secs: track.duration_secs,
                        output_duration_secs: probed.duration_secs,
                        sample_rate: Some(meta.sample_rate),
                        channels: Some(meta.channels),
                        message: "Verification failed — original file kept intact.".to_owned(),
                        warnings: item.warnings,
                    });
                    continue;
                }

                if let Err(err) = fs::rename(&temp_path, &out_path) {
                    let _ = fs::remove_file(&temp_path);
                    failed_count += 1;
                    items.push(ConversionItemResult {
                        track_id: item.track_id,
                        source_filename: item.source_filename,
                        output_path: None,
                        status: ConversionItemStatus::Failed,
                        preserved_genres: Vec::new(),
                        source_duration_secs: track.duration_secs,
                        output_duration_secs: probed.duration_secs,
                        sample_rate: Some(meta.sample_rate),
                        channels: Some(meta.channels),
                        message: format!("Failed to finalize AIFF file: {err}"),
                        warnings: item.warnings,
                    });
                    continue;
                }

                // Remove old non-standard file ONLY after verified AIFF is in place.
                if out_path != source_path {
                    let _ = fs::remove_file(source_path);
                }

                let final_canon = fs::canonicalize(&out_path).unwrap_or_else(|_| out_path.clone());
                let new_filename = final_canon
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| item.source_filename.clone());

                verified_count += 1;
                updates.push(ConvertedTrackUpdate {
                    track_id: item.track_id.clone(),
                    new_canonical_path: final_canon.to_string_lossy().into_owned(),
                    new_filename,
                    new_format: target_format.label().to_owned(),
                    detected_container: probed.detected_container,
                    extension_mismatch: probed.extension_mismatch,
                    codec: probed.codec,
                    sample_rate_hz: probed.sample_rate_hz,
                    bit_depth: probed.bit_depth,
                    bitrate_kbps: probed.bitrate_kbps,
                    bitrate_kind: probed.bitrate_kind,
                    channels: probed.channels,
                    preserved_genres: preserved_genres.clone(),
                    duration_secs: probed.duration_secs.or(Some(meta.duration_secs)),
                    file_size: probed.file_size,
                    modified_ms: probed.modified_ms,
                });

                items.push(ConversionItemResult {
                    track_id: item.track_id,
                    source_filename: item.source_filename,
                    output_path: Some(final_canon.to_string_lossy().into_owned()),
                    status: ConversionItemStatus::Verified,
                    preserved_genres,
                    source_duration_secs: track.duration_secs,
                    output_duration_secs: probed.duration_secs.or(Some(meta.duration_secs)),
                    sample_rate: Some(meta.sample_rate),
                    channels: Some(meta.channels),
                    message: format!("Converted to {} and verified.", target_format.label()),
                    warnings: item.warnings,
                });
            }
        }
    }

    progress.advance(
        total,
        Some(total),
        Some("Saving library & updating index…".to_owned()),
    );
    let report = ConversionReport {
        verified_count,
        failed_count,
        canceled_count,
        skipped_count,
        was_canceled,
        items,
    };
    (report, updates)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_test_aiff_sine(path: &Path, sample_rate: u32, secs: f64, amplitude: f64) {
        let frames = (sample_rate as f64 * secs).round() as u32;
        let channels = 2u16;
        let sound_data_bytes = frames * u32::from(channels) * 2;
        let mut file = File::create(path).unwrap();
        file.write_all(&[0u8; 54]).unwrap();
        for f in 0..frames {
            let t = f as f64 / sample_rate as f64;
            let val = ((2.0 * std::f64::consts::PI * 1000.0 * t).sin() * amplitude * 32_767.0)
                .round() as i16;
            file.write_all(&val.to_be_bytes()).unwrap();
            file.write_all(&val.to_be_bytes()).unwrap();
        }
        write_aiff_16bit_header(&mut file, sample_rate, channels, frames, sound_data_bytes)
            .unwrap();
    }

    #[test]
    fn resamples_96khz_aiff_to_48khz_for_xdj700_without_clipping() {
        let dir = std::env::temp_dir().join("gordium-convert-tests");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join(format!("hot-96k-{}.aiff", uuid::Uuid::new_v4()));
        write_test_aiff_sine(&path, 96_000, 0.25, 0.99);

        let probed_before = read_track_metadata(&path);
        let track = TrackRecord {
            id: "t96".to_owned(),
            canonical_path: path.to_string_lossy().into_owned(),
            root_id: "r1".to_owned(),
            filename: path.file_name().unwrap().to_string_lossy().into_owned(),
            folder_path: dir.to_string_lossy().into_owned(),
            title: Some("Hot Sine".to_owned()),
            artist: None,
            mix: None,
            release_album: None,
            label: None,
            year: None,
            bpm: None,
            musical_key: None,
            source_links: Vec::new(),
            playback_reports: Vec::new(),
            duration_secs: probed_before.duration_secs,
            format: "AIFF".to_owned(),
            detected_container: probed_before.detected_container,
            extension_mismatch: false,
            codec: probed_before.codec,
            sample_rate_hz: probed_before.sample_rate_hz,
            bit_depth: probed_before.bit_depth,
            bitrate_kbps: probed_before.bitrate_kbps,
            bitrate_kind: probed_before.bitrate_kind,
            channels: probed_before.channels,
            has_artwork: false,
            integrated_lufs: None,
            true_peak_dbtp: None,
            replay_gain_db: None,
            legacy_artwork_data_url: None,
            original_genres: vec!["Techno".to_owned()],
            previous_original_genres: None,
            source_tags_changed: false,
            approved_genre_id: None,
            swipe_deferred: false,
            availability: TrackAvailability::Available,
            file_size: probed_before.file_size,
            modified_ms: probed_before.modified_ms,
        };

        let cancel = AtomicBool::new(false);
        let id = track.id.clone();
        let (report, updates) = execute_in_place_conversion(
            std::slice::from_ref(&id),
            ConversionTargetFormat::Aiff,
            Some("xdj-700"),
            std::slice::from_ref(&track),
            &cancel,
        );

        let _ = fs::remove_file(&path);
        assert_eq!(report.verified_count, 1, "report: {:?}", report.items);
        let upd = &updates[0];
        assert_eq!(upd.sample_rate_hz, Some(48_000));
        assert_eq!(upd.preserved_genres, vec!["Techno".to_owned()]);
        assert!((upd.duration_secs.unwrap_or(0.0) - 0.25).abs() < 0.05);
    }

    #[test]
    fn transcodes_streaming_wav_with_placeholder_size_to_aiff() {
        let dir = std::env::temp_dir().join("gordium-convert-tests");
        let _ = fs::create_dir_all(&dir);
        let id = uuid::Uuid::new_v4();
        let wav_path = dir.join(format!("streaming-{id}.wav"));
        let aiff_path = dir.join(format!("streaming-{id}.aiff"));

        let sample_rate = 44_100u32;
        let channels = 2u16;
        let pcm_payload = vec![0u8; sample_rate as usize * channels as usize * 2];
        let mut wav = Vec::with_capacity(44 + pcm_payload.len());
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&u32::MAX.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&channels.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&(sample_rate * u32::from(channels) * 2).to_le_bytes());
        wav.extend_from_slice(&(channels * 2).to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&u32::MAX.to_le_bytes());
        wav.extend_from_slice(&pcm_payload);
        fs::write(&wav_path, &wav).unwrap();

        let cancel = AtomicBool::new(false);
        let result = transcode_to_aiff(&wav_path, &aiff_path, None, &cancel);
        let _ = fs::remove_file(&wav_path);
        let _ = fs::remove_file(&aiff_path);

        let meta = match result {
            Ok(meta) => meta,
            Err(TranscodeError::Canceled) => panic!("transcode was unexpectedly canceled"),
            Err(TranscodeError::Failed(err)) => panic!("transcode failed: {err}"),
        };
        assert_eq!(meta.sample_rate, 44_100);
        assert_eq!(meta.channels, 2);
        assert!(
            (meta.duration_secs - 1.0).abs() < 0.1,
            "unexpected duration: {}",
            meta.duration_secs
        );
    }

    #[test]
    fn treats_wav_misnamed_as_mp3_as_lossless_extension_mismatch() {
        let dir = std::env::temp_dir().join("gordium-convert-tests");
        let _ = fs::create_dir_all(&dir);
        let id = uuid::Uuid::new_v4();
        let fake_mp3_path = dir.join(format!("misnamed-{id}.mp3"));
        fs::write(&fake_mp3_path, b"placeholder").unwrap();

        let track = TrackRecord {
            id: "t-misnamed".to_owned(),
            canonical_path: fake_mp3_path.to_string_lossy().into_owned(),
            root_id: "r-1".to_owned(),
            filename: format!("misnamed-{id}.mp3"),
            folder_path: dir.to_string_lossy().into_owned(),
            title: Some("Misnamed Track".to_owned()),
            artist: None,
            mix: None,
            release_album: None,
            label: None,
            year: None,
            bpm: None,
            musical_key: None,
            source_links: Vec::new(),
            playback_reports: Vec::new(),
            duration_secs: Some(120.0),
            format: "MP3".to_owned(),
            detected_container: Some("WAV".to_owned()),
            extension_mismatch: true,
            codec: Some("PCM".to_owned()),
            sample_rate_hz: Some(32_000),
            bit_depth: Some(16),
            bitrate_kbps: Some(1024),
            bitrate_kind: Some("pcm_calculated".to_owned()),
            channels: Some(2),
            has_artwork: false,
            integrated_lufs: None,
            true_peak_dbtp: None,
            replay_gain_db: None,
            legacy_artwork_data_url: None,
            original_genres: Vec::new(),
            previous_original_genres: None,
            source_tags_changed: false,
            approved_genre_id: None,
            swipe_deferred: false,
            availability: TrackAvailability::Available,
            file_size: 1024,
            modified_ms: None,
        };

        let preview = build_conversion_preview(
            std::slice::from_ref(&track.id),
            ConversionTargetFormat::Aiff,
            Some("xdj-700"),
            std::slice::from_ref(&track),
        );
        let _ = fs::remove_file(&fake_mp3_path);

        assert_eq!(preview.convert_count, 1);
        assert_eq!(preview.lossy_warning_count, 0);
        let item = &preview.items[0];
        assert_eq!(item.source_format, "WAV");
        assert!(
            item.warnings
                .iter()
                .any(|w| w.contains("fixes the container and extension losslessly"))
        );
    }
}
