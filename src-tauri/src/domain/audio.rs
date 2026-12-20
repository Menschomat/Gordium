use std::fs::File;
use std::path::Path;
use std::time::UNIX_EPOCH;

use base64::Engine;
use lofty::config::{ParseOptions, WriteOptions};
use lofty::prelude::{Accessor, AudioFile, ItemKey, TagExt, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{ItemValue, Tag, TagItem, TagType};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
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

/// Returns true for audio formats that support standard embedded genre tagging in place.
/// WAV and unknown formats are locked until converted to a standard format (default AIFF).
pub fn is_id3_standard_format(format: &str) -> bool {
    matches!(
        format.to_ascii_uppercase().as_str(),
        "MP3" | "AIFF" | "AIF" | "M4A" | "AAC" | "FLAC"
    )
}

fn standard_tag_type_for_path(path: &Path) -> Result<TagType, String> {
    let format = format_label_for_path(path);
    match format.as_str() {
        "MP3" | "AIFF" | "AIF" => Ok(TagType::Id3v2),
        "M4A" | "AAC" => Ok(TagType::Mp4Ilst),
        "FLAC" => Ok(TagType::VorbisComments),
        other => Err(format!(
            "{other} does not support standard ID3 tags. Convert to AIFF first."
        )),
    }
}

/// Replaces all embedded genre items on a standard tag-capable audio file in place.
/// Passing an empty slice removes genre items cleanly.
pub fn write_genre_tags_to_file(path: &Path, genres: &[String]) -> Result<(), String> {
    let tag_type = standard_tag_type_for_path(path)?;
    let mut tagged = Probe::open(path)
        .map_err(|e| format!("Failed to open audio file for tagging: {e}"))?
        .read()
        .map_err(|e| format!("Failed to read audio tags: {e}"))?;

    if tagged.tag(tag_type).is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged
        .tag_mut(tag_type)
        .ok_or_else(|| "Unable to access standard tag container.".to_owned())?;

    tag.remove_key(&ItemKey::Genre);
    for genre in genres {
        let trimmed = genre.trim();
        if !trimmed.is_empty() {
            tag.push_unchecked(TagItem::new(
                ItemKey::Genre,
                ItemValue::Text(trimmed.to_owned()),
            ));
        }
    }

    tag.save_to_path(path, WriteOptions::default())
        .map_err(|e| format!("Failed to write genre tag to file: {e}"))?;
    Ok(())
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

/// Computes a fast normalized waveform envelope by seeking to ~`buckets` evenly spaced
/// timestamps and decoding a single packet at each position. Falls back to packet-skipping
/// sequential scanning if seeking is unsupported.
pub fn extract_waveform(path: &Path, buckets: usize) -> Result<WaveformData, String> {
    let bucket_count = buckets.clamp(16, 200);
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
    let n_frames = track.codec_params.n_frames;
    let time_base = track.codec_params.time_base;
    let duration_secs = match (n_frames, time_base) {
        (Some(frames), Some(tb)) if frames > 0 => {
            let t = tb.calc_time(frames);
            t.seconds as f64 + t.frac
        }
        _ => 0.0,
    };

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Unable to initialize audio decoder: {e}"))?;

    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    let measure_packet_peak = |decoder: &mut Box<dyn symphonia::core::codecs::Decoder>,
                               sample_buf: &mut Option<SampleBuffer<f32>>,
                               packet: &symphonia::core::formats::Packet|
     -> Option<f32> {
        let decoded = decoder.decode(packet).ok()?;
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let frames = decoded.frames();
        if frames == 0 {
            return None;
        }
        let buf = sample_buf
            .get_or_insert_with(|| SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
        if buf.capacity() < frames * channels {
            *buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        }
        buf.copy_interleaved_ref(decoded);
        let samples = buf.samples();
        let step = (frames / 8).max(1);
        let mut peak = 0.0_f32;
        let mut f = 0;
        while f < frames {
            let base = f * channels;
            for ch in 0..channels {
                if let Some(s) = samples.get(base + ch) {
                    let abs = s.abs();
                    if abs > peak {
                        peak = abs;
                    }
                }
            }
            f += step;
        }
        Some(peak)
    };

    let mut peaks: Vec<f32> = Vec::with_capacity(bucket_count);

    // Fast path: coarse seek to `bucket_count` timestamps and decode 1 packet each.
    let can_seek = n_frames.is_some_and(|n| n > sample_rate as u64 / 4);
    let mut seek_worked = false;
    if can_seek {
        let total_ts = n_frames.unwrap_or(0);
        let mut hits = 0usize;
        for i in 0..bucket_count {
            let ts = ((i as u128 * total_ts as u128) / bucket_count as u128) as u64;
            if format
                .seek(SeekMode::Coarse, SeekTo::TimeStamp { ts, track_id })
                .is_err()
            {
                break;
            }
            decoder.reset();
            let mut found = None;
            for _ in 0..4 {
                match format.next_packet() {
                    Ok(packet) if packet.track_id() == track_id => {
                        if let Some(p) = measure_packet_peak(&mut decoder, &mut sample_buf, &packet)
                        {
                            found = Some(p);
                            break;
                        }
                    }
                    Ok(_) => continue,
                    Err(SymphoniaError::ResetRequired) => {
                        decoder.reset();
                        continue;
                    }
                    Err(_) => break,
                }
            }
            if let Some(p) = found {
                hits += 1;
                peaks.push(p);
            } else {
                peaks.push(0.0);
            }
        }
        if hits >= bucket_count / 3 {
            seek_worked = true;
        } else {
            peaks.clear();
        }
    }

    // Fallback: packet-skipping sequential scan (decodes 1 in 16 packets).
    let mut fallback_frames: usize = 0;
    if !seek_worked {
        let _ = format.seek(SeekMode::Coarse, SeekTo::TimeStamp { ts: 0, track_id });
        decoder.reset();
        let max_frames = (MAX_WAVEFORM_DECODE_SECS * sample_rate as f64) as usize;
        let mut raw_peaks: Vec<f32> = Vec::with_capacity(bucket_count * 4);
        let mut pkt_idx: usize = 0;

        while fallback_frames < max_frames {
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
                Err(err) => return Err(format!("Waveform decode error: {err}")),
            };
            if packet.track_id() != track_id {
                continue;
            }
            fallback_frames += packet.dur() as usize;
            pkt_idx += 1;
            if pkt_idx % 16 != 1 {
                continue;
            }
            if let Some(p) = measure_packet_peak(&mut decoder, &mut sample_buf, &packet) {
                raw_peaks.push(p);
            }
        }

        if raw_peaks.is_empty() {
            return Err("Audio file contains no playable samples".to_owned());
        }
        peaks = (0..bucket_count)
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
            .collect();
    }

    let global_max = peaks.iter().copied().fold(0.0_f32, f32::max);
    if global_max > 0.0 {
        for p in &mut peaks {
            *p = (*p / global_max).clamp(0.0, 1.0);
        }
    }

    let final_duration = if duration_secs > 0.0 {
        duration_secs
    } else {
        fallback_frames as f64 / sample_rate as f64
    };

    Ok(WaveformData {
        duration_secs: final_duration,
        peaks,
    })
}
