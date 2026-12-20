use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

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

use super::audio::read_track_metadata;
use super::model::{GenreNode, GenreRule, TrackAvailability, TrackRecord};
use super::resolution::resolve_track;

const DURATION_TOLERANCE_SECS: f64 = 0.5;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExportTargetFormat {
    #[default]
    Aiff,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CollisionPolicy {
    Skip,
    #[default]
    UniqueName,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRecord {
    pub track_id: String,
    pub source_path: String,
    pub output_path: String,
    pub target_format: ExportTargetFormat,
    pub written_genre: Option<String>,
    pub verified: bool,
    pub exported_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportJobRequest {
    pub track_ids: Vec<String>,
    pub destination_dir: String,
    #[serde(default)]
    pub target_format: ExportTargetFormat,
    #[serde(default)]
    pub include_compressed: bool,
    #[serde(default)]
    pub collision_policy: CollisionPolicy,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PreviewAction {
    Convert,
    SkipCompressed,
    SkipUnavailable,
    SkipAlreadyExported,
    SkipCollision,
    ErrorSourceTarget,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPreviewItem {
    pub track_id: String,
    pub source_filename: String,
    pub source_format: String,
    pub target_format: String,
    pub output_path: Option<String>,
    pub proposed_genre: Option<String>,
    pub action: PreviewAction,
    pub estimated_bytes: u64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPreview {
    pub destination_dir: String,
    pub target_format: ExportTargetFormat,
    pub convert_count: usize,
    pub skip_compressed_count: usize,
    pub skip_unavailable_count: usize,
    pub skip_already_exported_count: usize,
    pub skip_collision_count: usize,
    pub error_count: usize,
    pub estimated_total_bytes: u64,
    pub lossy_warning_count: usize,
    pub items: Vec<ExportPreviewItem>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExportItemStatus {
    Verified,
    NeedsReview,
    Failed,
    Canceled,
    Skipped,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportItemResult {
    pub track_id: String,
    pub source_filename: String,
    pub output_path: Option<String>,
    pub status: ExportItemStatus,
    pub written_genre: Option<String>,
    pub verified_genre: Option<String>,
    pub source_duration_secs: Option<f64>,
    pub output_duration_secs: Option<f64>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    pub message: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportJobReport {
    pub destination_dir: String,
    pub verified_count: usize,
    pub needs_review_count: usize,
    pub failed_count: usize,
    pub canceled_count: usize,
    pub skipped_count: usize,
    pub was_canceled: bool,
    pub items: Vec<ExportItemResult>,
}

pub fn is_lossy_format(format: &str) -> bool {
    matches!(format.to_ascii_uppercase().as_str(), "MP3" | "M4A" | "AAC")
}

pub fn is_compressed_tag_capable(format: &str) -> bool {
    matches!(
        format.to_ascii_uppercase().as_str(),
        "MP3" | "M4A" | "AAC" | "FLAC"
    )
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn resolve_target_path(
    dest_root: &Path,
    track: &TrackRecord,
    root_path: Option<&str>,
    target_ext: &str,
    collision_policy: CollisionPolicy,
    used_in_batch: &mut HashSet<PathBuf>,
) -> (PathBuf, bool) {
    let source_path = Path::new(&track.canonical_path);
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("track");

    let rel_parent = if let Some(root) = root_path {
        source_path
            .parent()
            .and_then(|p| p.strip_prefix(Path::new(root)).ok())
            .filter(|rel| !rel.as_os_str().is_empty())
    } else {
        None
    };

    let target_dir = match rel_parent {
        Some(rel) => dest_root.join(rel),
        None => dest_root.to_path_buf(),
    };

    let initial = target_dir.join(format!("{stem}.{target_ext}"));
    let collides = initial.exists() || used_in_batch.contains(&initial);
    if !collides {
        used_in_batch.insert(initial.clone());
        return (initial, false);
    }

    if collision_policy == CollisionPolicy::Skip {
        return (initial, true);
    }

    let mut counter = 2usize;
    loop {
        let candidate = target_dir.join(format!("{stem} ({counter}).{target_ext}"));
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
        // Conservative estimate: 44.1 kHz stereo 16-bit PCM = 176,400 bytes/sec
        return (secs * 176_400.0) as u64 + 4096;
    }
    track.file_size.saturating_add(4096)
}

fn resolved_primary_genre_name(
    track: &TrackRecord,
    genres: &[GenreNode],
    rules: &[GenreRule],
) -> Option<String> {
    let resolution = resolve_track(track, genres, rules);
    let gid = resolution.resolved_genre_id()?;
    // Write ONLY the single approved genre name, never the slash-separated parent chain.
    genres.iter().find(|g| g.id == gid).map(|g| g.name.clone())
}

pub fn build_export_preview(
    request: &ExportJobRequest,
    tracks: &[TrackRecord],
    genres: &[GenreNode],
    rules: &[GenreRule],
    roots: &[(String, String)],
    exported_paths: &HashSet<String>,
) -> Result<ExportPreview, String> {
    let dest_trimmed = request.destination_dir.trim();
    if dest_trimmed.is_empty() {
        return Err("Choose a destination folder before previewing export.".to_owned());
    }
    let dest_root = PathBuf::from(dest_trimmed);
    let original_paths: HashSet<String> = tracks.iter().map(|t| t.canonical_path.clone()).collect();
    let root_map: std::collections::HashMap<&str, &str> = roots
        .iter()
        .map(|(id, p)| (id.as_str(), p.as_str()))
        .collect();
    let selected: HashSet<&str> = request.track_ids.iter().map(String::as_str).collect();
    let mut used_in_batch = HashSet::new();

    let mut items = Vec::new();
    let mut convert_count = 0usize;
    let mut skip_compressed_count = 0usize;
    let mut skip_unavailable_count = 0usize;
    let mut skip_already_exported_count = 0usize;
    let mut skip_collision_count = 0usize;
    let mut error_count = 0usize;
    let mut estimated_total_bytes = 0u64;
    let mut lossy_warning_count = 0usize;

    let target_ext = match request.target_format {
        ExportTargetFormat::Aiff => "aiff",
    };

    for track in tracks {
        if !selected.is_empty() && !selected.contains(track.id.as_str()) {
            continue;
        }
        let proposed_genre = resolved_primary_genre_name(track, genres, rules);
        let mut warnings = Vec::new();

        if exported_paths.contains(&track.canonical_path) {
            skip_already_exported_count += 1;
            items.push(ExportPreviewItem {
                track_id: track.id.clone(),
                source_filename: track.filename.clone(),
                source_format: track.format.clone(),
                target_format: target_ext.to_ascii_uppercase(),
                output_path: None,
                proposed_genre,
                action: PreviewAction::SkipAlreadyExported,
                estimated_bytes: 0,
                warnings: vec!["Previously exported copy — skipped to avoid recursion.".to_owned()],
            });
            continue;
        }

        if track.availability != TrackAvailability::Available
            || !Path::new(&track.canonical_path).exists()
        {
            skip_unavailable_count += 1;
            items.push(ExportPreviewItem {
                track_id: track.id.clone(),
                source_filename: track.filename.clone(),
                source_format: track.format.clone(),
                target_format: target_ext.to_ascii_uppercase(),
                output_path: None,
                proposed_genre,
                action: PreviewAction::SkipUnavailable,
                estimated_bytes: 0,
                warnings: vec!["Source file is offline or unreadable.".to_owned()],
            });
            continue;
        }

        if is_compressed_tag_capable(&track.format) && !request.include_compressed {
            skip_compressed_count += 1;
            items.push(ExportPreviewItem {
                track_id: track.id.clone(),
                source_filename: track.filename.clone(),
                source_format: track.format.clone(),
                target_format: target_ext.to_ascii_uppercase(),
                output_path: None,
                proposed_genre,
                action: PreviewAction::SkipCompressed,
                estimated_bytes: 0,
                warnings: vec![format!(
                    "{} already supports embedded tags — left untouched by default.",
                    track.format
                )],
            });
            continue;
        }

        if is_lossy_format(&track.format) {
            lossy_warning_count += 1;
            warnings.push(format!(
                "Lossy source ({}): converting to AIFF does not restore lost audio quality and increases file size.",
                track.format
            ));
        }

        let (output_path, had_collision) = resolve_target_path(
            &dest_root,
            track,
            root_map.get(track.root_id.as_str()).copied(),
            target_ext,
            request.collision_policy,
            &mut used_in_batch,
        );

        // Guard against overwriting any imported original file.
        let output_str = output_path.to_string_lossy().into_owned();
        let resolves_to_original = original_paths.contains(&output_str)
            || fs::canonicalize(&output_path)
                .ok()
                .is_some_and(|c| original_paths.contains(&c.to_string_lossy().into_owned()));
        if resolves_to_original {
            error_count += 1;
            items.push(ExportPreviewItem {
                track_id: track.id.clone(),
                source_filename: track.filename.clone(),
                source_format: track.format.clone(),
                target_format: target_ext.to_ascii_uppercase(),
                output_path: Some(output_str),
                proposed_genre,
                action: PreviewAction::ErrorSourceTarget,
                estimated_bytes: 0,
                warnings: vec!["Output path resolves to an original source file.".to_owned()],
            });
            continue;
        }

        if had_collision && request.collision_policy == CollisionPolicy::Skip {
            skip_collision_count += 1;
            items.push(ExportPreviewItem {
                track_id: track.id.clone(),
                source_filename: track.filename.clone(),
                source_format: track.format.clone(),
                target_format: target_ext.to_ascii_uppercase(),
                output_path: Some(output_str),
                proposed_genre,
                action: PreviewAction::SkipCollision,
                estimated_bytes: 0,
                warnings: vec!["Destination file already exists — will skip.".to_owned()],
            });
            continue;
        }

        if had_collision {
            warnings.push("Filename collision detected — unique suffix will be added.".to_owned());
        }

        let est = estimate_aiff_bytes(track);
        estimated_total_bytes = estimated_total_bytes.saturating_add(est);
        convert_count += 1;
        items.push(ExportPreviewItem {
            track_id: track.id.clone(),
            source_filename: track.filename.clone(),
            source_format: track.format.clone(),
            target_format: target_ext.to_ascii_uppercase(),
            output_path: Some(output_str),
            proposed_genre,
            action: PreviewAction::Convert,
            estimated_bytes: est,
            warnings,
        });
    }

    Ok(ExportPreview {
        destination_dir: dest_trimmed.to_owned(),
        target_format: request.target_format,
        convert_count,
        skip_compressed_count,
        skip_unavailable_count,
        skip_already_exported_count,
        skip_collision_count,
        error_count,
        estimated_total_bytes,
        lossy_warning_count,
        items,
    })
}

/// Encodes an IEEE 754 80-bit extended float for standard AIFF sample rates (fallback computes it).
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

struct DecodedAudioMeta {
    sample_rate: u32,
    channels: u16,
    duration_secs: f64,
}

fn transcode_to_aiff(
    source_path: &Path,
    temp_path: &Path,
    cancel_flag: &AtomicBool,
) -> Result<DecodedAudioMeta, String> {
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

    let mut pcm_bytes: Vec<u8> = Vec::new();
    let mut total_frames: u64 = 0;
    let mut sample_buf: Option<SampleBuffer<i16>> = None;

    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err("__CANCELED__".to_owned());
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
            Err(err) => return Err(format!("Decode error: {err}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => return Err(format!("Audio decode failed: {err}")),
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
            pcm_bytes.extend_from_slice(&sample.to_be_bytes());
        }
        total_frames += frames as u64;
    }

    if total_frames == 0 || channels == 0 {
        return Err("Source file decoded zero audio frames.".to_owned());
    }

    let sound_data_bytes = pcm_bytes.len() as u32;
    let comm_chunk_size = 18u32;
    let ssnd_chunk_size = 8u32.saturating_add(sound_data_bytes);
    let pad = if sound_data_bytes % 2 == 1 {
        1u32
    } else {
        0u32
    };
    let form_size = 4 + (8 + comm_chunk_size) + (8 + ssnd_chunk_size + pad);

    if let Some(parent) = temp_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create destination folder: {e}"))?;
    }

    let mut out = File::create(temp_path)
        .map_err(|e| format!("Failed to create temporary output file: {e}"))?;
    out.write_all(b"FORM")
        .and_then(|_| out.write_all(&form_size.to_be_bytes()))
        .and_then(|_| out.write_all(b"AIFF"))
        .and_then(|_| out.write_all(b"COMM"))
        .and_then(|_| out.write_all(&comm_chunk_size.to_be_bytes()))
        .and_then(|_| out.write_all(&channels.to_be_bytes()))
        .and_then(|_| out.write_all(&(total_frames as u32).to_be_bytes()))
        .and_then(|_| out.write_all(&16u16.to_be_bytes()))
        .and_then(|_| out.write_all(&u32_to_aiff_extended(sample_rate)))
        .and_then(|_| out.write_all(b"SSND"))
        .and_then(|_| out.write_all(&ssnd_chunk_size.to_be_bytes()))
        .and_then(|_| out.write_all(&0u32.to_be_bytes()))
        .and_then(|_| out.write_all(&0u32.to_be_bytes()))
        .and_then(|_| out.write_all(&pcm_bytes))
        .and_then(|_| {
            if pad == 1 {
                out.write_all(&[0u8])
            } else {
                Ok(())
            }
        })
        .and_then(|_| out.flush())
        .map_err(|e| format!("Failed to write AIFF output: {e}"))?;

    Ok(DecodedAudioMeta {
        sample_rate,
        channels,
        duration_secs: total_frames as f64 / sample_rate as f64,
    })
}

fn write_approved_tags_to_aiff(
    source_path: &Path,
    output_path: &Path,
    approved_genre: Option<&str>,
) -> Result<(), String> {
    let mut source_title = None;
    let mut source_artist = None;
    let mut source_picture = None;

    if let Ok(probe) = Probe::open(source_path)
        && let Ok(tagged) = probe.read()
        && let Some(primary) = tagged.primary_tag().or_else(|| tagged.first_tag())
    {
        source_title = primary.title().map(|s| s.into_owned());
        source_artist = primary.artist().map(|s| s.into_owned());
        source_picture = primary.pictures().first().cloned();
    }

    let mut target = Probe::open(output_path)
        .map_err(|e| format!("Failed to reopen output for tagging: {e}"))?
        .read()
        .map_err(|e| format!("Failed to parse output for tagging: {e}"))?;

    if target.tag(TagType::Id3v2).is_none() {
        target.insert_tag(Tag::new(TagType::Id3v2));
    }
    let tag = target
        .tag_mut(TagType::Id3v2)
        .ok_or_else(|| "Unable to create ID3v2 tag on AIFF output.".to_owned())?;

    if let Some(t) = source_title.filter(|s| !s.trim().is_empty()) {
        tag.set_title(t);
    }
    if let Some(a) = source_artist.filter(|s| !s.trim().is_empty()) {
        tag.set_artist(a);
    }
    if let Some(g) = approved_genre.filter(|s| !s.trim().is_empty()) {
        tag.push_unchecked(TagItem::new(ItemKey::Genre, ItemValue::Text(g.to_owned())));
    }
    if let Some(pic) = source_picture {
        tag.push_picture(pic);
    }

    tag.save_to_path(output_path, WriteOptions::default())
        .map_err(|e| format!("Failed to write ID3v2 tags to AIFF output: {e}"))?;
    Ok(())
}

pub fn execute_export_job(
    request: &ExportJobRequest,
    tracks: &[TrackRecord],
    genres: &[GenreNode],
    rules: &[GenreRule],
    roots: &[(String, String)],
    exported_paths: &HashSet<String>,
    cancel_flag: &AtomicBool,
) -> Result<(ExportJobReport, Vec<ExportRecord>), String> {
    cancel_flag.store(false, Ordering::Relaxed);
    let preview = build_export_preview(request, tracks, genres, rules, roots, exported_paths)?;
    let track_by_id: std::collections::HashMap<&str, &TrackRecord> =
        tracks.iter().map(|t| (t.id.as_str(), t)).collect();

    let mut results = Vec::new();
    let mut new_records = Vec::new();
    let mut verified_count = 0usize;
    let mut needs_review_count = 0usize;
    let mut failed_count = 0usize;
    let mut canceled_count = 0usize;
    let mut skipped_count = 0usize;
    let mut was_canceled = false;

    for item in preview.items {
        if cancel_flag.load(Ordering::Relaxed) {
            was_canceled = true;
            canceled_count += 1;
            results.push(ExportItemResult {
                track_id: item.track_id,
                source_filename: item.source_filename,
                output_path: item.output_path,
                status: ExportItemStatus::Canceled,
                written_genre: None,
                verified_genre: None,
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
            PreviewAction::SkipCompressed
            | PreviewAction::SkipUnavailable
            | PreviewAction::SkipAlreadyExported
            | PreviewAction::SkipCollision => {
                skipped_count += 1;
                results.push(ExportItemResult {
                    track_id: item.track_id,
                    source_filename: item.source_filename,
                    output_path: item.output_path,
                    status: ExportItemStatus::Skipped,
                    written_genre: None,
                    verified_genre: None,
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
            PreviewAction::ErrorSourceTarget => {
                failed_count += 1;
                results.push(ExportItemResult {
                    track_id: item.track_id,
                    source_filename: item.source_filename,
                    output_path: item.output_path,
                    status: ExportItemStatus::Failed,
                    written_genre: None,
                    verified_genre: None,
                    source_duration_secs: None,
                    output_duration_secs: None,
                    sample_rate: None,
                    channels: None,
                    message: "Refused to overwrite an original source file.".to_owned(),
                    warnings: item.warnings,
                });
            }
            PreviewAction::Convert => {
                let Some(track) = track_by_id.get(item.track_id.as_str()).copied() else {
                    failed_count += 1;
                    continue;
                };
                let Some(ref out_str) = item.output_path else {
                    failed_count += 1;
                    continue;
                };
                let out_path = PathBuf::from(out_str);
                let temp_name = format!(
                    ".gordium-part-{}",
                    out_path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("output.aiff")
                );
                let temp_path = out_path.with_file_name(temp_name);
                let source_path = Path::new(&track.canonical_path);

                let transcode_res = transcode_to_aiff(source_path, &temp_path, cancel_flag);
                let meta = match transcode_res {
                    Ok(m) => m,
                    Err(err) if err == "__CANCELED__" => {
                        let _ = fs::remove_file(&temp_path);
                        was_canceled = true;
                        canceled_count += 1;
                        results.push(ExportItemResult {
                            track_id: item.track_id,
                            source_filename: item.source_filename,
                            output_path: None,
                            status: ExportItemStatus::Canceled,
                            written_genre: None,
                            verified_genre: None,
                            source_duration_secs: track.duration_secs,
                            output_duration_secs: None,
                            sample_rate: None,
                            channels: None,
                            message: "Canceled mid-export; partial file removed.".to_owned(),
                            warnings: item.warnings,
                        });
                        continue;
                    }
                    Err(err) => {
                        let _ = fs::remove_file(&temp_path);
                        failed_count += 1;
                        results.push(ExportItemResult {
                            track_id: item.track_id,
                            source_filename: item.source_filename,
                            output_path: None,
                            status: ExportItemStatus::Failed,
                            written_genre: None,
                            verified_genre: None,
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

                if let Err(err) = write_approved_tags_to_aiff(
                    source_path,
                    &temp_path,
                    item.proposed_genre.as_deref(),
                ) {
                    let _ = fs::remove_file(&temp_path);
                    failed_count += 1;
                    results.push(ExportItemResult {
                        track_id: item.track_id,
                        source_filename: item.source_filename,
                        output_path: None,
                        status: ExportItemStatus::Failed,
                        written_genre: None,
                        verified_genre: None,
                        source_duration_secs: track.duration_secs,
                        output_duration_secs: Some(meta.duration_secs),
                        sample_rate: Some(meta.sample_rate),
                        channels: Some(meta.channels),
                        message: err,
                        warnings: item.warnings,
                    });
                    continue;
                }

                if let Err(err) = fs::rename(&temp_path, &out_path) {
                    let _ = fs::remove_file(&temp_path);
                    failed_count += 1;
                    results.push(ExportItemResult {
                        track_id: item.track_id,
                        source_filename: item.source_filename,
                        output_path: None,
                        status: ExportItemStatus::Failed,
                        written_genre: None,
                        verified_genre: None,
                        source_duration_secs: track.duration_secs,
                        output_duration_secs: Some(meta.duration_secs),
                        sample_rate: Some(meta.sample_rate),
                        channels: Some(meta.channels),
                        message: format!("Failed to finalize output file: {err}"),
                        warnings: item.warnings,
                    });
                    continue;
                }

                // Independent post-write verification.
                let verify = read_track_metadata(&out_path);
                let mut warnings = item.warnings;
                let verified_genre = verify.original_genres.first().cloned();
                let mut review_needed = false;

                if verify.availability != TrackAvailability::Available {
                    review_needed = true;
                    warnings.push("Output reopened with unreadable audio warning.".to_owned());
                }
                if let (Some(src_d), Some(out_d)) = (track.duration_secs, verify.duration_secs)
                    && (src_d - out_d).abs() > DURATION_TOLERANCE_SECS
                {
                    review_needed = true;
                    warnings.push(format!(
                        "Duration mismatch: source {src_d:.2}s vs output {out_d:.2}s."
                    ));
                }
                if let Some(ref expected_genre) = item.proposed_genre
                    && verified_genre.as_deref() != Some(expected_genre.as_str())
                {
                    review_needed = true;
                    warnings.push(format!(
                        "Genre tag readback mismatch: expected \"{expected_genre}\"."
                    ));
                }

                let status = if review_needed {
                    needs_review_count += 1;
                    ExportItemStatus::NeedsReview
                } else {
                    verified_count += 1;
                    ExportItemStatus::Verified
                };

                let canon_out = fs::canonicalize(&out_path)
                    .unwrap_or_else(|_| out_path.clone())
                    .to_string_lossy()
                    .into_owned();

                new_records.push(ExportRecord {
                    track_id: item.track_id.clone(),
                    source_path: track.canonical_path.clone(),
                    output_path: canon_out.clone(),
                    target_format: request.target_format,
                    written_genre: item.proposed_genre.clone(),
                    verified: status == ExportItemStatus::Verified,
                    exported_at_ms: now_ms(),
                });

                results.push(ExportItemResult {
                    track_id: item.track_id,
                    source_filename: item.source_filename,
                    output_path: Some(canon_out),
                    status,
                    written_genre: item.proposed_genre,
                    verified_genre,
                    source_duration_secs: track.duration_secs,
                    output_duration_secs: verify.duration_secs.or(Some(meta.duration_secs)),
                    sample_rate: Some(meta.sample_rate),
                    channels: Some(meta.channels),
                    message: if status == ExportItemStatus::Verified {
                        "Verified AIFF copy created. Original untouched.".to_owned()
                    } else {
                        "Output created with verification cautions.".to_owned()
                    },
                    warnings,
                });
            }
        }
    }

    Ok((
        ExportJobReport {
            destination_dir: preview.destination_dir,
            verified_count,
            needs_review_count,
            failed_count,
            canceled_count,
            skipped_count,
            was_canceled,
            items: results,
        },
        new_records,
    ))
}
