use std::fs::File;
use std::path::Path;
use std::time::UNIX_EPOCH;

use base64::Engine;
use lofty::config::ParseOptions;
use lofty::prelude::{Accessor, AudioFile, ItemKey, TaggedFileExt};
use lofty::probe::Probe;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::model::{TrackAvailability, WaveformData};

const MAX_ARTWORK_BYTES: usize = 512 * 1024;
const MAX_WAVEFORM_DECODE_SECS: f64 = 12.0 * 60.0;

pub fn is_supported_audio_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "wav" | "mp3" | "aiff" | "aif" | "flac" | "m4a" | "aac"
    )
}

pub fn format_label_for_path(path: &Path) -> String {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("wav") => "WAV".to_owned(),
        Some("mp3") => "MP3".to_owned(),
        Some("aiff") | Some("aif") => "AIFF".to_owned(),
        Some("flac") => "FLAC".to_owned(),
        Some("m4a") => "M4A".to_owned(),
        Some("aac") => "AAC".to_owned(),
        Some(other) => other.to_ascii_uppercase(),
        None => "AUDIO".to_owned(),
    }
}

pub fn content_type_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("wav") => "audio/wav",
        Some("mp3") => "audio/mpeg",
        Some("aiff") | Some("aif") => "audio/aiff",
        Some("flac") => "audio/flac",
        Some("m4a") => "audio/mp4",
        Some("aac") => "audio/aac",
        _ => "application/octet-stream",
    }
}

pub struct ProbedTrackInfo {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub duration_secs: Option<f64>,
    pub original_genres: Vec<String>,
    pub artwork_data_url: Option<String>,
    pub availability: TrackAvailability,
    pub file_size: u64,
    pub modified_ms: Option<u64>,
}

fn non_empty_trimmed(val: Option<String>) -> Option<String> {
    val.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn collect_embedded_genres(tagged: &lofty::file::TaggedFile) -> Vec<String> {
    let mut values = Vec::new();
    for tag in tagged.tags() {
        for item in tag.get_strings(&ItemKey::Genre) {
            let trimmed = item.trim();
            if !trimmed.is_empty() {
                values.push(trimmed.to_owned());
            }
        }
    }
    if values.is_empty()
        && let Some(primary) = tagged.primary_tag().or_else(|| tagged.first_tag())
        && let Some(genre) = primary.genre()
    {
        let trimmed = genre.trim();
        if !trimmed.is_empty() {
            values.push(trimmed.to_owned());
        }
    }
    // Preserve distinct raw entries in encounter order without splitting on arbitrary punctuation.
    let mut deduped = Vec::new();
    for val in values {
        if !deduped.contains(&val) {
            deduped.push(val);
        }
    }
    deduped
}

fn extract_artwork_data_url(tagged: &lofty::file::TaggedFile) -> Option<String> {
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag.pictures().first()?;
    if pic.data().is_empty() || pic.data().len() > MAX_ARTWORK_BYTES {
        return None;
    }
    let mime = pic.mime_type().map(|m| m.as_str()).unwrap_or("image/jpeg");
    let encoded = base64::engine::general_purpose::STANDARD.encode(pic.data());
    Some(format!("data:{mime};base64,{encoded}"))
}

/// Probes whether Symphonia can open and decode at least one packet or verify the header.
pub fn probe_decodable_duration(path: &Path) -> Result<Option<f64>, String> {
    let file = File::open(path).map_err(|e| format!("Unable to open file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or corrupted audio stream: {e}"))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No decodable audio track found".to_owned())?;

    let track_id = track.id;
    let duration_secs = match (track.codec_params.n_frames, track.codec_params.time_base) {
        (Some(n_frames), Some(tb)) => {
            let t = tb.calc_time(n_frames);
            Some(t.seconds as f64 + t.frac)
        }
        _ => None,
    };

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Unable to initialize audio decoder: {e}"))?;

    // Attempt to decode the first valid audio packet to catch broken bodies.
    loop {
        match format.next_packet() {
            Ok(packet) => {
                if packet.track_id() != track_id {
                    continue;
                }
                decoder
                    .decode(&packet)
                    .map_err(|e| format!("Audio decode failed: {e}"))?;
                break;
            }
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                return Err("Audio file contains no playable frames".to_owned());
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
            }
            Err(err) => {
                return Err(format!("Unable to read audio frames: {err}"));
            }
        }
    }

    Ok(duration_secs)
}

pub fn read_track_metadata(path: &Path) -> ProbedTrackInfo {
    let meta = std::fs::metadata(path).ok();
    let file_size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let modified_ms = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64);

    let mut title = None;
    let mut artist = None;
    let mut duration_secs = None;
    let mut original_genres = Vec::new();
    let mut artwork_data_url = None;

    if let Ok(probe) = Probe::open(path) {
        let parse_opts = ParseOptions::new().read_properties(true).read_tags(true);
        if let Ok(tagged) = probe.options(parse_opts).read() {
            if let Some(primary) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                title = non_empty_trimmed(primary.title().map(|s| s.into_owned()));
                artist = non_empty_trimmed(primary.artist().map(|s| s.into_owned()));
            }
            original_genres = collect_embedded_genres(&tagged);
            artwork_data_url = extract_artwork_data_url(&tagged);
            let dur = tagged.properties().duration();
            if !dur.is_zero() {
                duration_secs = Some(dur.as_secs_f64());
            }
        }
    }

    let availability = match probe_decodable_duration(path) {
        Ok(probed_dur) => {
            if duration_secs.is_none() {
                duration_secs = probed_dur;
            }
            TrackAvailability::Available
        }
        Err(reason) => TrackAvailability::Unreadable { reason },
    };

    ProbedTrackInfo {
        title,
        artist,
        duration_secs,
        original_genres,
        artwork_data_url,
        availability,
        file_size,
        modified_ms,
    }
}

/// Decodes real audio samples and computes normalized peak amplitudes across `buckets`.
pub fn extract_waveform(path: &Path, buckets: usize) -> Result<WaveformData, String> {
    let bucket_count = buckets.clamp(16, 400);
    let file = File::open(path).map_err(|e| format!("Unable to open audio file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or corrupted audio stream: {e}"))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No decodable audio track found".to_owned())?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44_100).max(1);
    let estimated_frames = track.codec_params.n_frames;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Unable to initialize audio decoder: {e}"))?;

    let max_frames = (MAX_WAVEFORM_DECODE_SECS * sample_rate as f64) as usize;
    let mut total_frames: usize = 0;

    // Fast path when total frame count is known; fallback collects coarse peaks then resamples.
    let mut raw_peaks: Vec<f32> = Vec::with_capacity(bucket_count.max(1024));
    let mut direct_buckets: Vec<f32> = vec![0.0; bucket_count];
    let use_direct = estimated_frames.is_some_and(|n| n > 0 && n as usize <= max_frames);
    let known_frames = estimated_frames.unwrap_or(0).max(1) as usize;
    let frames_per_bucket = (known_frames as f64 / bucket_count as f64).max(1.0);
    let coarse_stride = (sample_rate as usize / 20).max(1);
    let mut coarse_max: f32 = 0.0;
    let mut coarse_count: usize = 0;

    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        if total_frames >= max_frames {
            break;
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
            Err(err) => {
                return Err(format!("Waveform decode error: {err}"));
            }
        };

        if packet.track_id() != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => return Err(format!("Waveform decode failed: {err}")),
        };

        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let frames = decoded.frames();
        if frames == 0 {
            continue;
        }

        let buf = sample_buf
            .get_or_insert_with(|| SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
        if buf.capacity() < frames * channels {
            *buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        }
        buf.copy_interleaved_ref(decoded);
        let samples = buf.samples();

        for f in 0..frames {
            let base = f * channels;
            let mut peak = 0.0_f32;
            for ch in 0..channels {
                if let Some(s) = samples.get(base + ch) {
                    let abs = s.abs();
                    if abs > peak {
                        peak = abs;
                    }
                }
            }
            if use_direct {
                let idx = ((total_frames + f) as f64 / frames_per_bucket).floor() as usize;
                let clamped = idx.min(bucket_count - 1);
                if peak > direct_buckets[clamped] {
                    direct_buckets[clamped] = peak;
                }
            } else {
                if peak > coarse_max {
                    coarse_max = peak;
                }
                coarse_count += 1;
                if coarse_count >= coarse_stride {
                    raw_peaks.push(coarse_max);
                    coarse_max = 0.0;
                    coarse_count = 0;
                }
            }
        }
        total_frames += frames;
    }

    if !use_direct && coarse_count > 0 {
        raw_peaks.push(coarse_max);
    }

    if total_frames == 0 {
        return Err("Audio file contains no playable samples".to_owned());
    }

    let mut peaks = if use_direct {
        direct_buckets
    } else if raw_peaks.is_empty() {
        return Err("Unable to compute waveform peaks".to_owned());
    } else {
        (0..bucket_count)
            .map(|i| {
                let start = i * raw_peaks.len() / bucket_count;
                let end = ((i + 1) * raw_peaks.len() / bucket_count)
                    .max(start + 1)
                    .min(raw_peaks.len());
                raw_peaks[start..end]
                    .iter()
                    .copied()
                    .fold(0.0_f32, f32::max)
            })
            .collect()
    };

    let global_max = peaks.iter().copied().fold(0.0_f32, f32::max);
    if global_max > 0.0 {
        for p in &mut peaks {
            *p = (*p / global_max).clamp(0.0, 1.0);
        }
    }

    Ok(WaveformData {
        duration_secs: total_frames as f64 / sample_rate as f64,
        peaks,
    })
}
