use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::UNIX_EPOCH;

use lofty::config::{ParseOptions, ParsingMode, WriteOptions};
use lofty::prelude::{Accessor, AudioFile, ItemKey, TagExt, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{ItemValue, Tag, TagItem, TagType};
use symphonia::core::audio::sample::Sample;
use symphonia::core::codecs::audio::{
    AudioCodecId, AudioDecoder, AudioDecoderOptions, CODEC_ID_NULL_AUDIO,
};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::packet::Packet;
use symphonia::core::units::{Duration, Timestamp};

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

pub(crate) fn relaxed_tag_parse_options(read_properties: bool) -> ParseOptions {
    ParseOptions::new()
        .parsing_mode(ParsingMode::Relaxed)
        .read_properties(read_properties)
        .read_tags(true)
}

pub(crate) fn relaxed_tag_write_options() -> WriteOptions {
    WriteOptions::new().parse_options(relaxed_tag_parse_options(false))
}

/// Replaces all embedded genre items on a standard tag-capable audio file in place.
/// Passing an empty slice removes genre items cleanly.
pub fn write_genre_tags_to_file(path: &Path, genres: &[String]) -> Result<(), String> {
    let tag_type = standard_tag_type_for_path(path)?;
    let mut tagged = Probe::open(path)
        .map_err(|e| format!("Failed to open audio file for tagging: {e}"))?
        .options(relaxed_tag_parse_options(false))
        .read()
        .map_err(|e| format!("Failed to read audio tags: {e}"))?;

    if tagged.tag(tag_type).is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged
        .tag_mut(tag_type)
        .ok_or_else(|| "Unable to access standard tag container.".to_owned())?;

    tag.remove_key(ItemKey::Genre);
    for genre in genres {
        let trimmed = genre.trim();
        if !trimmed.is_empty() {
            tag.push_unchecked(TagItem::new(
                ItemKey::Genre,
                ItemValue::Text(trimmed.to_owned()),
            ));
        }
    }

    tag.save_to_path(path, relaxed_tag_write_options())
        .map_err(|e| format!("Failed to write genre tag to file: {e}"))?;
    Ok(())
}

/// Writes approved basic metadata fields (title, artist, album, year) in place on standard
/// tag-capable audio files. Never blanks an existing tag when a field is `None`.
pub fn write_metadata_to_file(
    path: &Path,
    title: Option<&str>,
    artist: Option<&str>,
    album: Option<&str>,
    year: Option<u32>,
) -> Result<(), String> {
    let tag_type = standard_tag_type_for_path(path)?;
    let mut tagged = Probe::open(path)
        .map_err(|e| format!("Failed to open audio file for tagging: {e}"))?
        .options(relaxed_tag_parse_options(false))
        .read()
        .map_err(|e| format!("Failed to read audio tags: {e}"))?;

    if tagged.tag(tag_type).is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged
        .tag_mut(tag_type)
        .ok_or_else(|| "Unable to access standard tag container.".to_owned())?;

    if let Some(t) = title.map(str::trim).filter(|s| !s.is_empty()) {
        tag.set_title(t.to_owned());
    }
    if let Some(a) = artist.map(str::trim).filter(|s| !s.is_empty()) {
        tag.set_artist(a.to_owned());
    }
    if let Some(al) = album.map(str::trim).filter(|s| !s.is_empty()) {
        tag.set_album(al.to_owned());
    }
    if let Some(y) = year.filter(|&v| v > 0)
        && let Ok(yr) = u16::try_from(y)
    {
        tag.set_date(lofty::tag::items::Timestamp {
            year: yr,
            ..Default::default()
        });
    }

    tag.save_to_path(path, relaxed_tag_write_options())
        .map_err(|e| format!("Failed to write metadata tags to file: {e}"))?;
    Ok(())
}

/// Writes DJ metadata tags (`BPM`, `Key`, `Label`) into a standard tag-capable audio file in place.
pub fn write_dj_tags_to_file(
    path: &Path,
    bpm: Option<f32>,
    musical_key: Option<&str>,
    label: Option<&str>,
) -> Result<(), String> {
    let tag_type = standard_tag_type_for_path(path)?;
    let mut tagged = Probe::open(path)
        .map_err(|e| format!("Failed to open audio file for DJ tag update: {e}"))?
        .options(relaxed_tag_parse_options(false))
        .read()
        .map_err(|e| format!("Failed to read audio tags: {e}"))?;

    if tagged.tag(tag_type).is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged
        .tag_mut(tag_type)
        .ok_or_else(|| "Unable to access standard tag container.".to_owned())?;

    if let Some(b) = bpm.filter(|&v| v.is_finite() && v > 0.0) {
        tag.insert_text(ItemKey::Bpm, format!("{}", b.round() as u32));
    }
    if let Some(k) = musical_key.map(str::trim).filter(|s| !s.is_empty()) {
        tag.insert_text(ItemKey::InitialKey, k.to_owned());
    }
    if let Some(l) = label.map(str::trim).filter(|s| !s.is_empty()) {
        tag.insert_text(ItemKey::Publisher, l.to_owned());
    }

    tag.save_to_path(path, relaxed_tag_write_options())
        .map_err(|e| format!("Failed to write DJ tags to file: {e}"))?;
    Ok(())
}

/// Writes non-destructive ReplayGain 2.0 track gain (`REPLAYGAIN_TRACK_GAIN`) and peak
/// (`REPLAYGAIN_TRACK_PEAK`) tags in place on standard tag-capable audio files.
pub fn write_replaygain_tags_to_file(
    path: &Path,
    gain_db: f64,
    peak_linear: f64,
) -> Result<(), String> {
    let tag_type = standard_tag_type_for_path(path)?;
    let mut tagged = Probe::open(path)
        .map_err(|e| format!("Failed to open audio file for ReplayGain tagging: {e}"))?
        .options(relaxed_tag_parse_options(false))
        .read()
        .map_err(|e| format!("Failed to read audio tags: {e}"))?;

    if tagged.tag(tag_type).is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged
        .tag_mut(tag_type)
        .ok_or_else(|| "Unable to access standard tag container.".to_owned())?;

    tag.insert_text(ItemKey::ReplayGainTrackGain, format!("{gain_db:+.2} dB"));
    tag.insert_text(ItemKey::ReplayGainTrackPeak, format!("{peak_linear:.6}"));

    tag.save_to_path(path, relaxed_tag_write_options())
        .map_err(|e| format!("Failed to write ReplayGain tags to file: {e}"))?;
    Ok(())
}

fn parse_replaygain_db(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let num_part = lower.strip_suffix("db").unwrap_or(&lower).trim();
    num_part
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && (-40.0..=40.0).contains(v))
}

fn read_replaygain_db(tagged: &lofty::file::TaggedFile) -> Option<f64> {
    for tag in tagged.tags() {
        if let Some(raw) = tag.get_string(ItemKey::ReplayGainTrackGain)
            && let Some(val) = parse_replaygain_db(raw)
        {
            return Some(val);
        }
    }
    None
}

/// Replaces the front cover artwork on a standard tag-capable audio file in place.
pub fn write_artwork_to_file(path: &Path, image_bytes: &[u8], mime: &str) -> Result<(), String> {
    use lofty::picture::{MimeType, Picture, PictureType};

    let tag_type = standard_tag_type_for_path(path)?;
    let mime_type = match mime {
        "image/jpeg" => MimeType::Jpeg,
        "image/png" => MimeType::Png,
        "image/webp" => MimeType::Unknown("image/webp".to_owned()),
        other => return Err(format!("Unsupported artwork MIME type: {other}")),
    };

    let mut tagged = Probe::open(path)
        .map_err(|e| format!("Failed to open audio file for artwork: {e}"))?
        .options(relaxed_tag_parse_options(false))
        .read()
        .map_err(|e| format!("Failed to read audio tags: {e}"))?;

    if tagged.tag(tag_type).is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged
        .tag_mut(tag_type)
        .ok_or_else(|| "Unable to access standard tag container.".to_owned())?;

    let picture = Picture::unchecked(image_bytes.to_vec())
        .pic_type(PictureType::CoverFront)
        .mime_type(mime_type)
        .build();
    tag.remove_picture_type(PictureType::CoverFront);
    tag.push_picture(picture);

    tag.save_to_path(path, relaxed_tag_write_options())
        .map_err(|e| format!("Failed to write artwork to file: {e}"))?;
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
    pub detected_container: Option<String>,
    pub extension_mismatch: bool,
    pub codec: Option<String>,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u16>,
    pub bitrate_kbps: Option<u32>,
    pub bitrate_kind: Option<String>,
    pub channels: Option<u16>,
    pub original_genres: Vec<String>,
    pub has_artwork: bool,
    pub replay_gain_db: Option<f64>,
    pub availability: TrackAvailability,
    pub file_size: u64,
    pub modified_ms: Option<u64>,
}

/// Sniffs file magic bytes independently of extension to detect container mismatches
/// (for example an MP3 renamed to `.wav`).
fn detect_container_from_magic(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut buf = [0u8; 16];
    let n = file.read(&mut buf).ok()?;
    if n >= 12 && &buf[0..4] == b"RIFF" && &buf[8..12] == b"WAVE" {
        return Some("WAV".to_owned());
    }
    if n >= 12 && &buf[0..4] == b"FORM" && (&buf[8..12] == b"AIFF" || &buf[8..12] == b"AIFC") {
        return Some("AIFF".to_owned());
    }
    if n >= 4 && &buf[0..4] == b"fLaC" {
        return Some("FLAC".to_owned());
    }
    if n >= 3 && &buf[0..3] == b"ID3" {
        return Some("MP3".to_owned());
    }
    if n >= 2 && buf[0] == 0xFF && (buf[1] & 0xE0) == 0xE0 {
        let layer = (buf[1] >> 1) & 0x03;
        if layer == 0 {
            return Some("AAC".to_owned());
        }
        return Some("MP3".to_owned());
    }
    if n >= 8 && &buf[4..8] == b"ftyp" {
        return Some("M4A".to_owned());
    }
    None
}

fn codec_display_name(codec: AudioCodecId) -> Option<String> {
    use symphonia::core::codecs::audio::well_known::*;
    match codec {
        CODEC_ID_PCM_S16LE
        | CODEC_ID_PCM_S16BE
        | CODEC_ID_PCM_S24LE
        | CODEC_ID_PCM_S24BE
        | CODEC_ID_PCM_S32LE
        | CODEC_ID_PCM_S32BE
        | CODEC_ID_PCM_F32LE
        | CODEC_ID_PCM_F32BE
        | CODEC_ID_PCM_F64LE
        | CODEC_ID_PCM_F64BE
        | CODEC_ID_PCM_U8
        | CODEC_ID_PCM_ALAW
        | CODEC_ID_PCM_MULAW
        | CODEC_ID_PCM_S16LE_PLANAR
        | CODEC_ID_PCM_S16BE_PLANAR
        | CODEC_ID_PCM_S24LE_PLANAR
        | CODEC_ID_PCM_S24BE_PLANAR
        | CODEC_ID_PCM_S32LE_PLANAR
        | CODEC_ID_PCM_S32BE_PLANAR
        | CODEC_ID_PCM_F32LE_PLANAR
        | CODEC_ID_PCM_F32BE_PLANAR
        | CODEC_ID_PCM_F64LE_PLANAR
        | CODEC_ID_PCM_F64BE_PLANAR
        | CODEC_ID_PCM_U8_PLANAR => Some("PCM".to_owned()),
        CODEC_ID_MP3 => Some("MP3".to_owned()),
        CODEC_ID_AAC => Some("AAC".to_owned()),
        CODEC_ID_ALAC => Some("ALAC".to_owned()),
        CODEC_ID_FLAC => Some("FLAC".to_owned()),
        CODEC_ID_NULL_AUDIO => None,
        _ => None,
    }
}

fn is_pcm_codec(codec: AudioCodecId) -> bool {
    codec_display_name(codec).as_deref() == Some("PCM")
}

struct ProbedStreamFacts {
    duration_secs: Option<f64>,
    codec: Option<String>,
    sample_rate_hz: Option<u32>,
    bit_depth: Option<u16>,
    channels: Option<u16>,
    is_pcm: bool,
}

fn non_empty_trimmed(val: Option<String>) -> Option<String> {
    val.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn collect_embedded_genres(tagged: &lofty::file::TaggedFile) -> Vec<String> {
    let mut values = Vec::new();
    for tag in tagged.tags() {
        for item in tag.get_strings(ItemKey::Genre) {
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

fn has_embedded_artwork(tagged: &lofty::file::TaggedFile) -> bool {
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else {
        return false;
    };
    tag.pictures()
        .first()
        .is_some_and(|pic| !pic.data().is_empty() && pic.data().len() <= MAX_ARTWORK_BYTES)
}

/// Reads the first embedded artwork picture directly from the audio file's tag header.
pub fn read_embedded_artwork(path: &Path) -> Option<(Vec<u8>, String)> {
    let tagged = Probe::open(path)
        .ok()?
        .options(relaxed_tag_parse_options(false))
        .read()
        .ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag.pictures().first()?;
    if pic.data().is_empty() || pic.data().len() > MAX_ARTWORK_BYTES {
        return None;
    }
    let mime = pic
        .mime_type()
        .map(|m| m.as_str())
        .unwrap_or("image/jpeg")
        .to_owned();
    Some((pic.data().to_vec(), mime))
}

enum ContainerIntegrity {
    Ok,
    StreamingHeader,
    Broken(String),
}

fn inspect_container_integrity(path: &Path, file_size: u64) -> ContainerIntegrity {
    if file_size == 0 {
        return ContainerIntegrity::Broken("Empty file (0 bytes).".to_owned());
    }
    let Ok(mut file) = File::open(path) else {
        return ContainerIntegrity::Ok;
    };
    let mut header = [0u8; 12];
    if file.read_exact(&mut header).is_err() {
        return ContainerIntegrity::Broken(
            "File is too small to contain a valid audio header.".to_owned(),
        );
    }
    let tolerance = 65_536u64;
    if &header[0..4] == b"RIFF" && &header[8..12] == b"WAVE" {
        let riff_size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        if riff_size == u32::MAX || riff_size == 0 {
            return ContainerIntegrity::StreamingHeader;
        }
        let declared_total = u64::from(riff_size).saturating_add(8);
        if declared_total > file_size.saturating_add(tolerance) {
            return ContainerIntegrity::Broken(format!(
                "Truncated WAV file: header declares {:.1} MB, only {:.1} MB on disk.",
                declared_total as f64 / 1_048_576.0,
                file_size as f64 / 1_048_576.0
            ));
        }
    } else if &header[0..4] == b"FORM" && (&header[8..12] == b"AIFF" || &header[8..12] == b"AIFC") {
        let form_size = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
        if form_size > 0 && form_size != u32::MAX {
            let declared_total = u64::from(form_size).saturating_add(8);
            if declared_total > file_size.saturating_add(tolerance) {
                return ContainerIntegrity::Broken(format!(
                    "Truncated AIFF file: header declares {:.1} MB, only {:.1} MB on disk.",
                    declared_total as f64 / 1_048_576.0,
                    file_size as f64 / 1_048_576.0
                ));
            }
        }
    }
    ContainerIntegrity::Ok
}

/// Probes whether Symphonia can open and decode at least one packet and extracts stream facts.
fn probe_stream_facts(path: &Path) -> Result<ProbedStreamFacts, String> {
    let file = File::open(path).map_err(|e| format!("Unable to open file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or corrupted audio stream: {e}"))?;

    let track = format
        .tracks()
        .iter()
        .find(|t| {
            t.codec_params
                .as_ref()
                .and_then(|cp| cp.audio())
                .is_some_and(|a| a.codec != CODEC_ID_NULL_AUDIO)
        })
        .ok_or_else(|| "No decodable audio track found".to_owned())?;

    let audio_params = track
        .codec_params
        .as_ref()
        .and_then(|cp| cp.audio())
        .ok_or_else(|| "No decodable audio track found".to_owned())?;

    let track_id = track.id;
    let codec_type = audio_params.codec;
    let sample_rate_hz = audio_params.sample_rate.filter(|&sr| sr > 0);
    let bit_depth = audio_params
        .bits_per_sample
        .filter(|&bd| bd > 0)
        .map(|bd| bd as u16);
    let channels = audio_params
        .channels
        .as_ref()
        .map(|c| c.count() as u16)
        .filter(|&ch| ch > 0);
    let codec = codec_display_name(codec_type);
    let is_pcm = is_pcm_codec(codec_type);

    let duration_secs = match (track.num_frames, track.time_base) {
        (Some(n_frames), Some(tb)) if n_frames > 0 => tb
            .calc_duration(Duration::new(n_frames))
            .map(|t| t.as_secs_f64()),
        _ => None,
    };

    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(audio_params, &AudioDecoderOptions::default())
        .map_err(|e| format!("Unable to initialize audio decoder: {e}"))?;

    // Attempt to decode the first valid audio packet to catch broken bodies.
    loop {
        match format.next_packet() {
            Ok(Some(packet)) => {
                if packet.track_id != track_id {
                    continue;
                }
                decoder
                    .decode(&packet)
                    .map_err(|e| format!("Audio decode failed: {e}"))?;
                break;
            }
            Ok(None) => {
                return Err("Audio file contains no playable frames".to_owned());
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

    Ok(ProbedStreamFacts {
        duration_secs,
        codec,
        sample_rate_hz,
        bit_depth,
        channels,
        is_pcm,
    })
}

pub fn read_track_metadata(path: &Path) -> ProbedTrackInfo {
    let meta = std::fs::metadata(path).ok();
    let file_size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let modified_ms = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64);

    let ext_format = format_label_for_path(path);
    let detected_container = detect_container_from_magic(path);
    let extension_mismatch = detected_container.as_deref().is_some_and(|detected| {
        detected != ext_format && !(ext_format == "AIF" && detected == "AIFF")
    });

    let mut title = None;
    let mut artist = None;
    let mut duration_secs = None;
    let mut original_genres = Vec::new();
    let mut has_artwork = false;
    let mut replay_gain_db = None;
    let mut tag_sample_rate_hz = None;
    let mut tag_bit_depth = None;
    let mut tag_bitrate_kbps = None;
    let mut tag_channels = None;

    if let Ok(probe) = Probe::open(path) {
        let parse_opts = relaxed_tag_parse_options(true);
        if let Ok(tagged) = probe.options(parse_opts).read() {
            if let Some(primary) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                title = non_empty_trimmed(primary.title().map(|s| s.into_owned()));
                artist = non_empty_trimmed(primary.artist().map(|s| s.into_owned()));
            }
            original_genres = collect_embedded_genres(&tagged);
            has_artwork = has_embedded_artwork(&tagged);
            replay_gain_db = read_replaygain_db(&tagged);
            let props = tagged.properties();
            let dur = props.duration();
            if !dur.is_zero() {
                duration_secs = Some(dur.as_secs_f64());
            }
            tag_sample_rate_hz = props.sample_rate().filter(|&sr| sr > 0);
            tag_bit_depth = props.bit_depth().filter(|&bd| bd > 0).map(|bd| bd as u16);
            tag_bitrate_kbps = props.audio_bitrate().filter(|&br| br > 0);
            tag_channels = props.channels().filter(|&ch| ch > 0).map(|ch| ch as u16);
        }
    }

    let mut codec = None;
    let mut sample_rate_hz = tag_sample_rate_hz;
    let mut bit_depth = tag_bit_depth;
    let mut channels = tag_channels;
    let mut is_pcm = false;

    let integrity = inspect_container_integrity(path, file_size);
    let is_streaming_header = matches!(integrity, ContainerIntegrity::StreamingHeader);
    let availability = match integrity {
        ContainerIntegrity::Broken(reason) => TrackAvailability::Unreadable { reason },
        ContainerIntegrity::Ok | ContainerIntegrity::StreamingHeader => {
            match probe_stream_facts(path) {
                Ok(facts) => {
                    if duration_secs.is_none() {
                        duration_secs = facts.duration_secs;
                    }
                    codec = facts.codec;
                    if sample_rate_hz.is_none() {
                        sample_rate_hz = facts.sample_rate_hz;
                    }
                    if bit_depth.is_none() {
                        bit_depth = facts.bit_depth;
                    }
                    if channels.is_none() {
                        channels = facts.channels;
                    }
                    is_pcm = facts.is_pcm;
                    TrackAvailability::Available
                }
                Err(reason) => TrackAvailability::Unreadable { reason },
            }
        }
    };

    // Repair bogus durations on piped/streamed PCM WAVs whose RIFF size is 0xFFFFFFFF or 0.
    if is_pcm && let (Some(sr), Some(bd), Some(ch)) = (sample_rate_hz, bit_depth, channels) {
        let bytes_per_sec = (sr as f64) * (ch as f64) * (bd as f64 / 8.0);
        if bytes_per_sec > 0.0 {
            let implausible_duration = duration_secs
                .is_some_and(|dur| dur * bytes_per_sec > (file_size as f64) * 2.0 + 65_536.0);
            if is_streaming_header || implausible_duration {
                duration_secs = Some((file_size.saturating_sub(44) as f64) / bytes_per_sec);
            }
        }
    }

    // Distinguish calculated PCM bitrate from container-reported average bitrate.
    // Unknown values remain None (never 0).
    let (bitrate_kbps, bitrate_kind) = if is_pcm {
        match (sample_rate_hz, bit_depth, channels) {
            (Some(sr), Some(bd), Some(ch)) => {
                let kbps = ((sr as u64) * (bd as u64) * (ch as u64) / 1000) as u32;
                (
                    Some(kbps).filter(|&v| v > 0),
                    Some("pcm_calculated".to_owned()),
                )
            }
            _ => (
                tag_bitrate_kbps,
                tag_bitrate_kbps.map(|_| "average".to_owned()),
            ),
        }
    } else if let Some(br) = tag_bitrate_kbps {
        (Some(br), Some("average".to_owned()))
    } else if let Some(dur) = duration_secs
        && dur > 0.1
        && file_size > 0
    {
        let est = (((file_size as f64) * 8.0) / dur / 1000.0).round() as u32;
        (Some(est).filter(|&v| v > 0), Some("average".to_owned()))
    } else {
        (None, None)
    };

    ProbedTrackInfo {
        title,
        artist,
        duration_secs,
        detected_container,
        extension_mismatch,
        codec,
        sample_rate_hz,
        bit_depth,
        bitrate_kbps,
        bitrate_kind,
        channels,
        original_genres,
        has_artwork,
        replay_gain_db,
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

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or corrupted audio stream: {e}"))?;

    let track = format
        .tracks()
        .iter()
        .find(|t| {
            t.codec_params
                .as_ref()
                .and_then(|cp| cp.audio())
                .is_some_and(|a| a.codec != CODEC_ID_NULL_AUDIO)
        })
        .ok_or_else(|| "No decodable audio track found".to_owned())?;

    let audio_params = track
        .codec_params
        .as_ref()
        .and_then(|cp| cp.audio())
        .ok_or_else(|| "No decodable audio track found".to_owned())?;

    let track_id = track.id;
    let sample_rate = audio_params.sample_rate.unwrap_or(44_100).max(1);
    let n_frames = track.num_frames;
    let time_base = track.time_base;
    let duration_secs = match (n_frames, time_base) {
        (Some(frames), Some(tb)) if frames > 0 => tb
            .calc_duration(Duration::new(frames))
            .map(|t| t.as_secs_f64())
            .unwrap_or(0.0),
        _ => 0.0,
    };

    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(audio_params, &AudioDecoderOptions::default())
        .map_err(|e| format!("Unable to initialize audio decoder: {e}"))?;

    let mut sample_buf: Vec<f32> = Vec::new();

    let measure_packet_peak = |decoder: &mut Box<dyn AudioDecoder>,
                               sample_buf: &mut Vec<f32>,
                               packet: &Packet|
     -> Option<f32> {
        let decoded = decoder.decode(packet).ok()?;
        let channels = decoded.spec().channels().count().max(1);
        let frames = decoded.frames();
        if frames == 0 {
            return None;
        }
        sample_buf.resize(decoded.samples_interleaved(), f32::MID);
        decoded.copy_to_slice_interleaved(&mut *sample_buf);
        let step = (frames / 8).max(1);
        let mut peak = 0.0_f32;
        let mut f = 0;
        while f < frames {
            let base = f * channels;
            for ch in 0..channels {
                if let Some(s) = sample_buf.get(base + ch) {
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
            let ts = ((i as u128 * total_ts as u128) / bucket_count as u128) as i64;
            if format
                .seek(
                    SeekMode::Coarse,
                    SeekTo::Timestamp {
                        ts: Timestamp::new(ts),
                        track_id,
                    },
                )
                .is_err()
            {
                break;
            }
            decoder.reset();
            let mut found = None;
            for _ in 0..4 {
                match format.next_packet() {
                    Ok(Some(packet)) if packet.track_id == track_id => {
                        if let Some(p) = measure_packet_peak(&mut decoder, &mut sample_buf, &packet)
                        {
                            found = Some(p);
                            break;
                        }
                    }
                    Ok(Some(_)) => continue,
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
        let _ = format.seek(
            SeekMode::Coarse,
            SeekTo::Timestamp {
                ts: Timestamp::new(0),
                track_id,
            },
        );
        decoder.reset();
        let max_frames = (MAX_WAVEFORM_DECODE_SECS * sample_rate as f64) as usize;
        let mut raw_peaks: Vec<f32> = Vec::with_capacity(bucket_count * 4);
        let mut pkt_idx: usize = 0;

        while fallback_frames < max_frames {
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
                Err(err) => return Err(format!("Waveform decode error: {err}")),
            };
            if packet.track_id != track_id {
                continue;
            }
            fallback_frames += packet.dur.get() as usize;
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    fn temp_wav_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("gordium-audio-tests");
        let _ = fs::create_dir_all(&dir);
        dir.join(format!("{name}-{}.wav", uuid::Uuid::new_v4()))
    }

    fn build_wav_bytes(riff_size: u32, data_chunk_size: u32, pcm_payload: &[u8]) -> Vec<u8> {
        let mut buf = Vec::with_capacity(44 + pcm_payload.len());
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&riff_size.to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
        buf.extend_from_slice(&2u16.to_le_bytes()); // stereo
        buf.extend_from_slice(&44_100u32.to_le_bytes());
        buf.extend_from_slice(&(44_100u32 * 4).to_le_bytes());
        buf.extend_from_slice(&4u16.to_le_bytes());
        buf.extend_from_slice(&16u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_chunk_size.to_le_bytes());
        buf.extend_from_slice(pcm_payload);
        buf
    }

    #[test]
    fn detects_truncated_wav_as_unreadable() {
        let path = temp_wav_path("truncated");
        let payload = vec![0u8; 4_096];
        let declared_size = 10_000_000u32;
        fs::write(
            &path,
            build_wav_bytes(declared_size, declared_size - 36, &payload),
        )
        .unwrap();

        let info = read_track_metadata(&path);
        let _ = fs::remove_file(&path);

        match info.availability {
            TrackAvailability::Unreadable { reason } => {
                assert!(
                    reason.contains("Truncated WAV"),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected Unreadable, got {other:?}"),
        }
    }

    #[test]
    fn repairs_streaming_wav_placeholder_duration() {
        let path = temp_wav_path("streaming");
        let one_sec_pcm = vec![0u8; 44_100 * 4];
        fs::write(&path, build_wav_bytes(u32::MAX, u32::MAX, &one_sec_pcm)).unwrap();

        let info = read_track_metadata(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(info.availability, TrackAvailability::Available);
        let dur = info.duration_secs.expect("expected duration_secs");
        assert!(
            (dur - 1.0).abs() < 0.1,
            "expected ~1.0s duration, got {dur}"
        );
    }

    #[test]
    fn writes_genre_tag_to_mp3_with_nonstandard_tyer_frame() {
        let dir = std::env::temp_dir().join("gordium-audio-tests");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join(format!("nonstandard-tyer-{}.mp3", uuid::Uuid::new_v4()));

        // ID3v2.3 TYER frame with duplicated null-separated year value.
        let tyer_payload = b"\x002025\x002025\x00";
        let mut id3_body = Vec::new();
        id3_body.extend_from_slice(b"TYER");
        id3_body.extend_from_slice(&(tyer_payload.len() as u32).to_be_bytes());
        id3_body.extend_from_slice(&[0u8, 0u8]);
        id3_body.extend_from_slice(tyer_payload);

        let tag_size = id3_body.len() as u32;
        let syncsafe = [
            ((tag_size >> 21) & 0x7f) as u8,
            ((tag_size >> 14) & 0x7f) as u8,
            ((tag_size >> 7) & 0x7f) as u8,
            (tag_size & 0x7f) as u8,
        ];

        let mut mp3 = Vec::new();
        mp3.extend_from_slice(b"ID3\x03\x00\x00");
        mp3.extend_from_slice(&syncsafe);
        mp3.extend_from_slice(&id3_body);

        // Two minimal MPEG-1 Layer III 320 kbps 48 kHz frames (960 bytes each).
        for _ in 0..2 {
            let mut frame = vec![0u8; 960];
            frame[0..4].copy_from_slice(&[0xFF, 0xFB, 0xE4, 0x44]);
            mp3.extend_from_slice(&frame);
        }

        fs::write(&path, &mp3).unwrap();

        let write_result = write_genre_tags_to_file(&path, &["House".to_owned()]);
        assert!(write_result.is_ok(), "write failed: {write_result:?}");

        let info = read_track_metadata(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(info.original_genres, vec!["House".to_owned()]);
    }

    #[test]
    fn writes_and_reads_replaygain_tags_on_mp3() {
        let dir = std::env::temp_dir().join("gordium-audio-tests");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join(format!("replaygain-{}.mp3", uuid::Uuid::new_v4()));

        let mut mp3 = Vec::new();
        mp3.extend_from_slice(b"ID3\x04\x00\x00\x00\x00\x00\x00");
        for _ in 0..2 {
            let mut frame = vec![0u8; 960];
            frame[0..4].copy_from_slice(&[0xFF, 0xFB, 0xE4, 0x44]);
            mp3.extend_from_slice(&frame);
        }
        fs::write(&path, &mp3).unwrap();

        let write_result = write_replaygain_tags_to_file(&path, -3.25, 0.891251);
        assert!(write_result.is_ok(), "write failed: {write_result:?}");

        let info = read_track_metadata(&path);
        let _ = fs::remove_file(&path);
        let rg = info.replay_gain_db.expect("expected replay_gain_db");
        assert!((rg - (-3.25)).abs() < 0.01, "expected -3.25 dB, got {rg}");
    }
}
