use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use lofty::config::WriteOptions;
use lofty::prelude::{Accessor, ItemKey, TagExt, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{ItemValue, Tag, TagItem, TagType};
use serde::{Deserialize, Serialize};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::audio::{is_id3_standard_format, read_track_metadata};
use super::model::{TrackAvailability, TrackRecord};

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
    matches!(format.to_ascii_uppercase().as_str(), "MP3" | "M4A" | "AAC")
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
    tracks: &[TrackRecord],
) -> ConversionPreview {
    let selected: HashSet<&str> = track_ids.iter().map(String::as_str).collect();
    let target_ext = target_format.extension();
    let target_label = target_format.label();
    let mut used_in_batch = HashSet::new();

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

        if is_id3_standard_format(&track.format) {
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
        if is_lossy_format(&track.format) {
            lossy_warning_count += 1;
            warnings.push(format!(
                "Lossy source ({}): converting to {target_label} does not restore lost audio quality.",
                track.format
            ));
        }

        let (output_path, had_collision) = resolve_in_place_target(
            Path::new(&track.canonical_path),
            target_ext,
            &mut used_in_batch,
        );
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
            source_format: track.format.clone(),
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

fn transcode_to_aiff(
    source_path: &Path,
    temp_path: &Path,
    cancel_flag: &AtomicBool,
) -> Result<DecodedAudioMeta, TranscodeError> {
    let file = File::open(source_path).map_err(|e| format!("Unable to open source file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = source_path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or corrupted source audio: {e}"))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No decodable audio track found.".to_owned())?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44_100).max(1);
    let mut channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(0);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Unable to initialize decoder: {e}"))?;

    let out_file = File::create(temp_path)
        .map_err(|e| format!("Failed to create temporary AIFF file: {e}"))?;
    let mut out = BufWriter::new(out_file);
    // Reserve the 54-byte AIFF header (FORM + AIFF + COMM + SSND prefix) and patch it at EOF.
    out.write_all(&[0u8; 54])
        .map_err(|e| format!("Failed to initialize temporary AIFF file: {e}"))?;

    let mut sound_data_bytes: u64 = 0;
    let mut total_frames: u64 = 0;
    let mut sample_buf: Option<SampleBuffer<i16>> = None;

    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(TranscodeError::Canceled);
        }
        let packet = match format.next_packet() {
            Ok(packet) => packet,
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
        if packet.track_id() != track_id {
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
        let spec = *decoded.spec();
        if channels == 0 {
            channels = spec.channels.count().max(1) as u16;
        }
        let frames = decoded.frames();
        if frames == 0 {
            continue;
        }
        let buf = sample_buf
            .get_or_insert_with(|| SampleBuffer::<i16>::new(decoded.capacity() as u64, spec));
        if buf.capacity() < frames * channels as usize {
            *buf = SampleBuffer::<i16>::new(decoded.capacity() as u64, spec);
        }
        buf.copy_interleaved_ref(decoded);
        for &sample in buf.samples() {
            out.write_all(&sample.to_be_bytes())
                .map_err(|e| format!("Failed to write AIFF audio data: {e}"))?;
        }
        sound_data_bytes = sound_data_bytes.saturating_add((buf.samples().len() as u64) * 2);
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
    let mut source_picture = None;
    let mut genres: Vec<String> = fallback_genres.to_vec();

    if let Ok(probe) = Probe::open(source_path)
        && let Ok(tagged) = probe.read()
        && let Some(primary) = tagged.primary_tag().or_else(|| tagged.first_tag())
    {
        source_title = primary.title().map(|s| s.into_owned());
        source_artist = primary.artist().map(|s| s.into_owned());
        source_picture = primary.pictures().first().cloned();
        if genres.is_empty() {
            for item in primary.get_strings(&ItemKey::Genre) {
                let trimmed = item.trim();
                if !trimmed.is_empty() && !genres.contains(&trimmed.to_owned()) {
                    genres.push(trimmed.to_owned());
                }
            }
        }
    }

    let mut target = Probe::open(output_path)
        .map_err(|e| format!("Failed to reopen AIFF for tagging: {e}"))?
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

    tag.save_to_path(output_path, WriteOptions::default())
        .map_err(|e| format!("Failed to write ID3v2 tags to AIFF file: {e}"))?;

    Ok(genres)
}

pub fn execute_in_place_conversion(
    track_ids: &[String],
    target_format: ConversionTargetFormat,
    tracks: &[TrackRecord],
    cancel_flag: &AtomicBool,
) -> (ConversionReport, Vec<ConvertedTrackUpdate>) {
    cancel_flag.store(false, Ordering::Relaxed);
    let preview = build_conversion_preview(track_ids, target_format, tracks);
    let track_by_id: std::collections::HashMap<&str, &TrackRecord> =
        tracks.iter().map(|t| (t.id.as_str(), t)).collect();

    let mut items = Vec::new();
    let mut updates = Vec::new();
    let mut verified_count = 0usize;
    let mut failed_count = 0usize;
    let mut canceled_count = 0usize;
    let mut skipped_count = 0usize;
    let mut was_canceled = false;

    for item in preview.items {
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

                let meta = match transcode_to_aiff(source_path, &temp_path, cancel_flag) {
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
