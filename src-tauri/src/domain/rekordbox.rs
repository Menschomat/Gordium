use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use quick_xml::Reader;
use quick_xml::escape::escape;
use quick_xml::events::{BytesStart, Event};
use serde::{Deserialize, Serialize};

use super::audio::is_id3_standard_format;
use super::model::{GenreNode, TrackRecord};

#[derive(Debug, Clone)]
pub struct RekordboxTrack {
    pub track_id: Option<String>,
    pub canonical_path: String,
    pub format: Option<String>,
    pub file_exists: bool,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u32>,
    pub bpm: Option<f32>,
    pub musical_key: Option<String>,
    pub label: Option<String>,
    pub raw_children_xml: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RekordboxFieldDiff {
    pub field: String,
    pub gordium_value: Option<String>,
    pub rekordbox_value: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RekordboxTrackDiff {
    pub track_id: String,
    pub filename: String,
    pub format: String,
    pub converted_from_format: Option<String>,
    pub id3_locked: bool,
    pub canonical_path: String,
    pub diffs: Vec<RekordboxFieldDiff>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RekordboxNewTrack {
    pub track_id: String,
    pub filename: String,
    pub format: String,
    pub genre: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RekordboxScanReport {
    pub xml_path: String,
    pub rekordbox_track_count: usize,
    pub matched_count: usize,
    pub format_converted_count: usize,
    pub in_sync_count: usize,
    pub diff_tracks: Vec<RekordboxTrackDiff>,
    pub gordium_only_tracks: Vec<RekordboxNewTrack>,
    pub rekordbox_only_count: usize,
    pub gordium_only_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RekordboxPullEntry {
    pub track_id: String,
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RekordboxPullReport {
    pub updated_count: usize,
    pub skipped_locked_count: usize,
    pub failed: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RekordboxExportReport {
    pub output_path: String,
    pub exported_tracks: usize,
    pub preserved_cues_tracks: usize,
    pub relinked_tracks: usize,
    pub passthrough_tracks: usize,
    pub preserved_playlists: bool,
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn encode_rekordbox_location(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let mut encoded = String::with_capacity(normalized.len() + 24);
    encoded.push_str("file://localhost");
    if !normalized.starts_with('/') {
        encoded.push('/');
    }
    for b in normalized.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                encoded.push(b as char);
            }
            other => {
                encoded.push('%');
                encoded.push_str(&format!("{other:02X}"));
            }
        }
    }
    encoded
}

/// Decodes a Rekordbox XML `Location` attribute (`file://localhost/...` or `file:///...`)
/// into a local filesystem path string.
pub fn decode_rekordbox_location(location: &str) -> Option<String> {
    let trimmed = location.trim();
    let rest = trimmed
        .strip_prefix("file://localhost")
        .or_else(|| trimmed.strip_prefix("file://"))?;
    let decoded = percent_decode(rest);
    if !decoded.starts_with('/') {
        // Skip non-local streaming URIs such as `file://localhostsoundcloud:tracks:...`
        // or `file://localhostapple-music:tracks:...`.
        return None;
    }
    // On Windows paths encoded as `/C:/Music/...`, drop the leading slash before drive letter.
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        return Some(decoded[1..].to_owned());
    }
    Some(decoded)
}

fn non_empty(val: Option<String>) -> Option<String> {
    val.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn format_from_path(path: &str) -> Option<String> {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())?
        .to_ascii_uppercase();
    match ext.as_str() {
        "AIF" | "AIFF" | "AIFC" => Some("AIFF".to_owned()),
        "WAV" | "WAVE" => Some("WAV".to_owned()),
        "MP3" => Some("MP3".to_owned()),
        "FLAC" => Some("FLAC".to_owned()),
        "M4A" => Some("M4A".to_owned()),
        "ALAC" => Some("ALAC".to_owned()),
        "OGG" => Some("OGG".to_owned()),
        "" => None,
        other => Some(other.to_owned()),
    }
}

fn rekordbox_kind_for_format(format: &str) -> String {
    match format.to_ascii_uppercase().as_str() {
        "AIFF" | "AIF" | "AIFC" => "AIFF File".to_owned(),
        "WAV" | "WAVE" => "WAV File".to_owned(),
        "MP3" => "MP3 File".to_owned(),
        "FLAC" => "FLAC File".to_owned(),
        "M4A" | "ALAC" => "M4A File".to_owned(),
        "OGG" => "OGG File".to_owned(),
        other if !other.is_empty() => format!("{other} File"),
        _ => "Unknown Format".to_owned(),
    }
}

/// Builds a case-insensitive `(parent_dir, file_stem)` key for matching
/// format-converted tracks (e.g. `.wav` → `.aiff`) in the same folder.
pub fn stem_key(path: &str) -> Option<(String, String)> {
    let p = Path::new(path);
    let parent = p.parent()?;
    let stem = p.file_stem()?.to_str()?.trim().to_ascii_lowercase();
    if stem.is_empty() {
        return None;
    }
    let normalized_parent = fs::canonicalize(parent)
        .unwrap_or_else(|_| parent.to_path_buf())
        .to_string_lossy()
        .to_ascii_lowercase();
    Some((normalized_parent, stem))
}

/// Indexes only missing Rekordbox tracks (whose file no longer exists on disk)
/// by unambiguous `(parent_dir, file_stem)`. Collisions are omitted.
pub fn build_missing_stem_index(
    rb_tracks: &[RekordboxTrack],
) -> HashMap<(String, String), &RekordboxTrack> {
    let mut index: HashMap<(String, String), Option<&RekordboxTrack>> = HashMap::new();
    for rt in rb_tracks {
        if rt.file_exists {
            continue;
        }
        let Some(key) = stem_key(&rt.canonical_path) else {
            continue;
        };
        index
            .entry(key)
            .and_modify(|slot| *slot = None)
            .or_insert(Some(rt));
    }
    index
        .into_iter()
        .filter_map(|(k, v)| v.map(|rt| (k, rt)))
        .collect()
}

/// Matches a Gordium track against Rekordbox tracks by exact path first, then
/// falls back to unambiguous missing stem matching across different formats.
/// Returns `(rekordbox_track, is_format_converted)`.
pub fn match_rekordbox_track<'a>(
    gt: &TrackRecord,
    rb_by_path: &HashMap<&str, &'a RekordboxTrack>,
    rb_missing_by_stem: &HashMap<(String, String), &'a RekordboxTrack>,
) -> Option<(&'a RekordboxTrack, bool)> {
    if let Some(rt) = rb_by_path.get(gt.canonical_path.as_str()) {
        return Some((rt, false));
    }
    let key = stem_key(&gt.canonical_path)?;
    let rt = rb_missing_by_stem.get(&key)?;
    let gt_fmt =
        format_from_path(&gt.canonical_path).unwrap_or_else(|| gt.format.to_ascii_uppercase());
    let rt_fmt = rt.format.as_deref().unwrap_or("");
    if rt_fmt.is_empty() || rt_fmt.eq_ignore_ascii_case(&gt_fmt) {
        return None;
    }
    Some((rt, true))
}

fn extract_track_from_start(start: &BytesStart<'_>) -> Option<RekordboxTrack> {
    let mut track_id = None;
    let mut location_raw = None;
    let mut title = None;
    let mut artist = None;
    let mut album = None;
    let mut genre = None;
    let mut year = None;
    let mut bpm = None;
    let mut musical_key = None;
    let mut label = None;

    for attr in start.attributes().flatten() {
        let key = attr.key.as_ref();
        let Ok(val) = attr.normalized_value(quick_xml::XmlVersion::Explicit1_0) else {
            continue;
        };
        let s = val.into_owned();
        match key {
            b"TrackID" => track_id = non_empty(Some(s)),
            b"Location" => location_raw = non_empty(Some(s)),
            b"Name" => title = non_empty(Some(s)),
            b"Artist" => artist = non_empty(Some(s)),
            b"Album" => album = non_empty(Some(s)),
            b"Genre" => genre = non_empty(Some(s)),
            b"Year" => {
                year = s
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .filter(|&y| (1900..=2100).contains(&y));
            }
            b"AverageBpm" => {
                bpm = s
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|&b| b.is_finite() && (20.0..=400.0).contains(&b));
            }
            b"Tonality" => musical_key = non_empty(Some(s)),
            b"Label" => label = non_empty(Some(s)),
            _ => {}
        }
    }

    let loc = location_raw?;
    let decoded = decode_rekordbox_location(&loc)?;
    let canonical_path = fs::canonicalize(&decoded)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or(decoded);
    let format = format_from_path(&canonical_path);
    let file_exists = Path::new(&canonical_path).exists();

    Some(RekordboxTrack {
        track_id,
        canonical_path,
        format,
        file_exists,
        title,
        artist,
        album,
        genre,
        year,
        bpm,
        musical_key,
        label,
        raw_children_xml: String::new(),
    })
}

fn serialize_tag(e: &BytesStart<'_>, self_closing: bool) -> String {
    let name_q = e.name();
    let name = String::from_utf8_lossy(name_q.as_ref());
    let mut out = format!("<{name}");
    for attr in e.attributes().flatten() {
        let k = String::from_utf8_lossy(attr.key.as_ref());
        if let Ok(v) = attr.normalized_value(quick_xml::XmlVersion::Explicit1_0) {
            out.push_str(&format!(" {k}=\"{}\"", escape(v.as_ref())));
        }
    }
    if self_closing {
        out.push_str("/>");
    } else {
        out.push('>');
    }
    out
}

fn serialize_empty_child(e: &BytesStart<'_>) -> String {
    serialize_tag(e, true)
}

/// Streams `<COLLECTION>` from `xml_path`, returning:
/// 1. Raw serialized XML for every `<TRACK>` whose `TrackID` is NOT in `consumed_track_ids`
///    (both local `RB only` tracks and streaming tracks like SoundCloud/Apple Music).
/// 2. The highest numeric `TrackID` seen across ALL `<TRACK>` entries in the source XML.
fn extract_unmatched_source_tracks(
    xml_path: &Path,
    consumed_track_ids: &HashSet<String>,
) -> (Vec<String>, u64) {
    let Ok(file) = File::open(xml_path) else {
        return (Vec::new(), 0);
    };
    let mut reader = Reader::from_reader(BufReader::new(file));
    reader.config_mut().trim_text(true);

    let mut buf = Vec::new();
    let mut in_collection = false;
    let mut current_xml: Option<String> = None;
    let mut max_id = 0u64;
    let mut passthrough = Vec::new();

    let extract_id = |e: &BytesStart<'_>| -> Option<String> {
        for attr in e.attributes().flatten() {
            if attr.key.as_ref() == b"TrackID"
                && let Ok(v) = attr.normalized_value(quick_xml::XmlVersion::Explicit1_0)
            {
                let s = v.trim().to_owned();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    };

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = e.name();
                if tag.as_ref() == b"COLLECTION" {
                    in_collection = true;
                } else if in_collection && tag.as_ref() == b"TRACK" {
                    let tid = extract_id(&e);
                    if let Some(id_num) = tid.as_deref().and_then(|s| s.parse::<u64>().ok()) {
                        max_id = max_id.max(id_num);
                    }
                    let is_consumed = tid
                        .as_deref()
                        .is_some_and(|id| consumed_track_ids.contains(id));
                    if !is_consumed {
                        current_xml = Some(serialize_tag(&e, false));
                    } else {
                        current_xml = None;
                    }
                } else if let Some(ref mut xml) = current_xml {
                    xml.push_str(&serialize_tag(&e, false));
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = e.name();
                if in_collection && tag.as_ref() == b"TRACK" {
                    let tid = extract_id(&e);
                    if let Some(id_num) = tid.as_deref().and_then(|s| s.parse::<u64>().ok()) {
                        max_id = max_id.max(id_num);
                    }
                    let is_consumed = tid
                        .as_deref()
                        .is_some_and(|id| consumed_track_ids.contains(id));
                    if !is_consumed {
                        passthrough.push(serialize_tag(&e, true));
                    }
                } else if let Some(ref mut xml) = current_xml {
                    xml.push_str(&serialize_tag(&e, true));
                }
            }
            Ok(Event::End(e)) => {
                let tag = e.name();
                if tag.as_ref() == b"COLLECTION" {
                    in_collection = false;
                } else if tag.as_ref() == b"TRACK" {
                    if let Some(mut xml) = current_xml.take() {
                        xml.push_str("</TRACK>");
                        passthrough.push(xml);
                    }
                } else if let Some(ref mut xml) = current_xml {
                    let name = String::from_utf8_lossy(tag.as_ref());
                    xml.push_str(&format!("</{name}>"));
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    (passthrough, max_id)
}

/// Parses `<COLLECTION><TRACK ...>` entries from a Rekordbox XML file,
/// preserving `<TEMPO>` and `<POSITION_MARK>` children verbatim for export.
pub fn parse_rekordbox_xml(xml_path: &Path) -> Result<Vec<RekordboxTrack>, String> {
    if !xml_path.exists() || !xml_path.is_file() {
        return Err(format!(
            "Rekordbox XML file not found: {}",
            xml_path.display()
        ));
    }
    let file = File::open(xml_path).map_err(|e| format!("Failed to open Rekordbox XML: {e}"))?;
    let mut reader = Reader::from_reader(BufReader::new(file));
    reader.config_mut().trim_text(true);

    let mut buf = Vec::new();
    let mut in_collection = false;
    let mut current_track: Option<RekordboxTrack> = None;
    let mut tracks = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = e.name();
                if tag.as_ref() == b"COLLECTION" {
                    in_collection = true;
                } else if in_collection && tag.as_ref() == b"TRACK" {
                    current_track = extract_track_from_start(&e);
                } else if let Some(ref mut tr) = current_track
                    && matches!(tag.as_ref(), b"TEMPO" | b"POSITION_MARK")
                {
                    tr.raw_children_xml.push_str(&serialize_empty_child(&e));
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = e.name();
                if in_collection && tag.as_ref() == b"TRACK" {
                    if let Some(tr) = extract_track_from_start(&e) {
                        tracks.push(tr);
                    }
                } else if let Some(ref mut tr) = current_track
                    && matches!(tag.as_ref(), b"TEMPO" | b"POSITION_MARK")
                {
                    tr.raw_children_xml.push_str(&serialize_empty_child(&e));
                }
            }
            Ok(Event::End(e)) => {
                let tag = e.name();
                if tag.as_ref() == b"COLLECTION" {
                    in_collection = false;
                } else if tag.as_ref() == b"TRACK"
                    && let Some(tr) = current_track.take()
                {
                    tracks.push(tr);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(format!(
                    "Failed to parse Rekordbox XML at byte {}: {e}",
                    reader.error_position()
                ));
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(tracks)
}

fn effective_gordium_genre_name(
    track: &TrackRecord,
    genre_by_id: &HashMap<&str, &GenreNode>,
) -> Option<String> {
    if let Some(gid) = track.approved_genre_id.as_deref()
        && let Some(g) = genre_by_id.get(gid)
    {
        return Some(g.name.clone());
    }
    track.original_genres.first().cloned()
}

fn normalize_cmp(val: Option<&str>) -> String {
    val.unwrap_or("").trim().to_ascii_lowercase()
}

fn format_bpm(bpm: f32) -> String {
    format!("{bpm:.2}")
}

/// Computes field-level differences between Rekordbox XML tracks and Gordium tracks.
pub fn compute_rekordbox_diff(
    xml_path: &str,
    rb_tracks: &[RekordboxTrack],
    gordium_tracks: &[TrackRecord],
    genres: &[GenreNode],
) -> RekordboxScanReport {
    let genre_by_id: HashMap<&str, &GenreNode> =
        genres.iter().map(|g| (g.id.as_str(), g)).collect();
    let rb_by_path: HashMap<&str, &RekordboxTrack> = rb_tracks
        .iter()
        .map(|t| (t.canonical_path.as_str(), t))
        .collect();
    let rb_missing_by_stem = build_missing_stem_index(rb_tracks);

    let mut matched_count = 0usize;
    let mut format_converted_count = 0usize;
    let mut in_sync_count = 0usize;
    let mut diff_tracks = Vec::new();
    let mut gordium_only_tracks = Vec::new();

    for gt in gordium_tracks {
        let Some((rt, is_converted)) = match_rekordbox_track(gt, &rb_by_path, &rb_missing_by_stem)
        else {
            gordium_only_tracks.push(RekordboxNewTrack {
                track_id: gt.id.clone(),
                filename: gt.filename.clone(),
                format: gt.format.clone(),
                genre: effective_gordium_genre_name(gt, &genre_by_id),
            });
            continue;
        };
        matched_count += 1;
        if is_converted {
            format_converted_count += 1;
        }

        let mut diffs = Vec::new();

        let mut check_str = |field: &str, g_val: Option<String>, r_val: Option<String>| {
            if r_val.is_none() && g_val.is_none() {
                return;
            }
            if normalize_cmp(g_val.as_deref()) != normalize_cmp(r_val.as_deref()) {
                diffs.push(RekordboxFieldDiff {
                    field: field.to_owned(),
                    gordium_value: g_val,
                    rekordbox_value: r_val,
                });
            }
        };

        check_str("title", gt.title.clone(), rt.title.clone());
        check_str("artist", gt.artist.clone(), rt.artist.clone());
        check_str("album", gt.release_album.clone(), rt.album.clone());
        check_str(
            "genre",
            effective_gordium_genre_name(gt, &genre_by_id),
            rt.genre.clone(),
        );
        check_str(
            "year",
            gt.year.map(|y| y.to_string()),
            rt.year.map(|y| y.to_string()),
        );
        check_str("key", gt.musical_key.clone(), rt.musical_key.clone());
        check_str("label", gt.label.clone(), rt.label.clone());

        let bpm_differs = match (gt.bpm, rt.bpm) {
            (Some(gb), Some(rb)) => (gb - rb).abs() > 0.05,
            (None, None) => false,
            _ => true,
        };
        if bpm_differs {
            diffs.push(RekordboxFieldDiff {
                field: "bpm".to_owned(),
                gordium_value: gt.bpm.map(format_bpm),
                rekordbox_value: rt.bpm.map(format_bpm),
            });
        }

        if diffs.is_empty() && !is_converted {
            in_sync_count += 1;
        } else {
            diff_tracks.push(RekordboxTrackDiff {
                track_id: gt.id.clone(),
                filename: gt.filename.clone(),
                format: gt.format.clone(),
                converted_from_format: if is_converted {
                    rt.format.clone()
                } else {
                    None
                },
                id3_locked: !is_id3_standard_format(&gt.format),
                canonical_path: gt.canonical_path.clone(),
                diffs,
            });
        }
    }

    diff_tracks.sort_by_key(|a| a.filename.to_lowercase());
    gordium_only_tracks.sort_by_key(|a| a.filename.to_lowercase());

    let gordium_only_count = gordium_only_tracks.len();
    let rekordbox_only_count = rb_tracks.len().saturating_sub(matched_count);

    RekordboxScanReport {
        xml_path: xml_path.to_owned(),
        rekordbox_track_count: rb_tracks.len(),
        matched_count,
        format_converted_count,
        in_sync_count,
        diff_tracks,
        gordium_only_tracks,
        rekordbox_only_count,
        gordium_only_count,
    }
}

/// Extracts `<PLAYLISTS>...</PLAYLISTS>` verbatim from a Rekordbox XML file.
fn extract_playlists_xml(xml_path: &Path) -> Option<String> {
    let raw = fs::read_to_string(xml_path).ok()?;
    let start = raw.find("<PLAYLISTS")?;
    let end_tag = "</PLAYLISTS>";
    let end = raw[start..].find(end_tag)?;
    Some(raw[start..start + end + end_tag.len()].to_owned())
}

/// Exports Gordium's library to a Rekordbox-compatible XML file, preserving any
/// `<TEMPO>` beatgrids, `<POSITION_MARK>` cues, `TrackID`s, and `<PLAYLISTS>` from
/// `source_xml_path` — including relinking format-converted tracks (e.g. `.wav` → `.aiff`).
pub fn export_rekordbox_xml(
    source_xml_path: Option<&Path>,
    output_path: &Path,
    gordium_tracks: &[TrackRecord],
    genres: &[GenreNode],
) -> Result<RekordboxExportReport, String> {
    let source_tracks = source_xml_path
        .and_then(|p| parse_rekordbox_xml(p).ok())
        .unwrap_or_default();
    let rb_by_path: HashMap<&str, &RekordboxTrack> = source_tracks
        .iter()
        .map(|t| (t.canonical_path.as_str(), t))
        .collect();
    let rb_missing_by_stem = build_missing_stem_index(&source_tracks);

    let mut consumed_rb_ids = HashSet::new();
    for track in gordium_tracks {
        if let Some((rt, _)) = match_rekordbox_track(track, &rb_by_path, &rb_missing_by_stem)
            && let Some(ref tid) = rt.track_id
        {
            consumed_rb_ids.insert(tid.clone());
        }
    }

    let (passthrough_xml, max_all_id) = source_xml_path
        .map(|p| extract_unmatched_source_tracks(p, &consumed_rb_ids))
        .unwrap_or_default();
    let max_local_id = source_tracks
        .iter()
        .filter_map(|t| t.track_id.as_deref()?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    let mut next_fresh_id = max_all_id.max(max_local_id) + 1;
    let mut used_track_ids = HashSet::new();
    let total_entries = gordium_tracks.len() + passthrough_xml.len();
    let passthrough_tracks = passthrough_xml.len();

    let playlists_xml = source_xml_path.and_then(extract_playlists_xml);
    let preserved_playlists = playlists_xml.is_some();

    let genre_by_id: HashMap<&str, &GenreNode> =
        genres.iter().map(|g| (g.id.as_str(), g)).collect();

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create export directory: {e}"))?;
    }

    let tmp_path: PathBuf = output_path.with_extension("xml.tmp");
    let file =
        File::create(&tmp_path).map_err(|e| format!("Failed to create Rekordbox XML file: {e}"))?;
    let mut out = BufWriter::new(file);

    writeln!(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>")
        .and_then(|_| writeln!(out, "<DJ_PLAYLISTS Version=\"1.0.0\">"))
        .and_then(|_| {
            writeln!(
                out,
                "  <PRODUCT Name=\"Gordium\" Version=\"{}\" Company=\"Gordium\"/>",
                env!("CARGO_PKG_VERSION")
            )
        })
        .and_then(|_| writeln!(out, "  <COLLECTION Entries=\"{total_entries}\">"))
        .map_err(|e| format!("Failed to write Rekordbox XML header: {e}"))?;

    let mut preserved_cues_tracks = 0usize;
    let mut relinked_tracks = 0usize;

    for track in gordium_tracks {
        let matched = match_rekordbox_track(track, &rb_by_path, &rb_missing_by_stem);
        let track_id = if let Some((rt, is_converted)) = matched {
            if is_converted {
                relinked_tracks += 1;
            }
            if let Some(ref tid) = rt.track_id
                && used_track_ids.insert(tid.clone())
            {
                tid.clone()
            } else {
                let id = next_fresh_id.to_string();
                next_fresh_id += 1;
                used_track_ids.insert(id.clone());
                id
            }
        } else {
            let id = next_fresh_id.to_string();
            next_fresh_id += 1;
            used_track_ids.insert(id.clone());
            id
        };

        let name = track.title.as_deref().unwrap_or(&track.filename);
        let artist = track.artist.as_deref().unwrap_or("");
        let album = track.release_album.as_deref().unwrap_or("");
        let genre = effective_gordium_genre_name(track, &genre_by_id).unwrap_or_default();
        let label = track.label.as_deref().unwrap_or("");
        let key = track.musical_key.as_deref().unwrap_or("");
        let kind = rekordbox_kind_for_format(&track.format);
        let year = track.year.map(|y| y.to_string()).unwrap_or_default();
        let bpm = track.bpm.map(format_bpm).unwrap_or_default();
        let total_time = track
            .duration_secs
            .map(|d| (d.round().max(0.0) as u64).to_string())
            .unwrap_or_default();
        let location = encode_rekordbox_location(&track.canonical_path);

        write!(
            out,
            "    <TRACK TrackID=\"{}\" Name=\"{}\" Artist=\"{}\" Album=\"{}\" Genre=\"{}\" Kind=\"{}\" Label=\"{}\" Year=\"{}\" AverageBpm=\"{}\" Tonality=\"{}\" TotalTime=\"{}\" Size=\"{}\" Location=\"{}\"",
            escape(&track_id),
            escape(name),
            escape(artist),
            escape(album),
            escape(&genre),
            escape(&kind),
            escape(label),
            escape(&year),
            escape(&bpm),
            escape(key),
            escape(&total_time),
            track.file_size,
            escape(&location)
        )
        .map_err(|e| format!("Failed to write Rekordbox XML track: {e}"))?;

        if let Some((rt, _)) = matched
            && !rt.raw_children_xml.is_empty()
        {
            preserved_cues_tracks += 1;
            writeln!(out, ">\n      {}\n    </TRACK>", rt.raw_children_xml)
                .map_err(|e| format!("Failed to write Rekordbox XML cues: {e}"))?;
        } else {
            writeln!(out, "/>")
                .map_err(|e| format!("Failed to finish Rekordbox XML track: {e}"))?;
        }
    }

    for raw_track in &passthrough_xml {
        writeln!(out, "    {raw_track}")
            .map_err(|e| format!("Failed to write passthrough Rekordbox track: {e}"))?;
    }

    writeln!(out, "  </COLLECTION>").map_err(|e| format!("Failed to close COLLECTION: {e}"))?;
    if let Some(playlists) = playlists_xml {
        writeln!(out, "  {playlists}")
            .and_then(|_| writeln!(out, "</DJ_PLAYLISTS>"))
            .and_then(|_| out.flush())
            .map_err(|e| format!("Failed to write preserved PLAYLISTS: {e}"))?;
    } else {
        writeln!(out, "  <PLAYLISTS>")
            .and_then(|_| writeln!(out, "    <NODE Type=\"0\" Name=\"ROOT\" Count=\"0\"/>"))
            .and_then(|_| writeln!(out, "  </PLAYLISTS>"))
            .and_then(|_| writeln!(out, "</DJ_PLAYLISTS>"))
            .and_then(|_| out.flush())
            .map_err(|e| format!("Failed to finalize Rekordbox XML: {e}"))?;
    }

    drop(out);
    fs::rename(&tmp_path, output_path)
        .map_err(|e| format!("Failed to replace Rekordbox XML file: {e}"))?;

    Ok(RekordboxExportReport {
        output_path: output_path.to_string_lossy().into_owned(),
        exported_tracks: gordium_tracks.len(),
        preserved_cues_tracks,
        relinked_tracks,
        passthrough_tracks,
        preserved_playlists,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::TrackAvailability;

    fn sample_track(id: &str, path: &str, title: &str, artist: &str, genre: &str) -> TrackRecord {
        TrackRecord {
            id: id.to_owned(),
            canonical_path: path.to_owned(),
            root_id: "r1".to_owned(),
            filename: Path::new(path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            folder_path: Path::new(path)
                .parent()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            title: Some(title.to_owned()),
            artist: Some(artist.to_owned()),
            mix: None,
            release_album: None,
            label: None,
            year: Some(2024),
            bpm: Some(132.0),
            musical_key: Some("8A".to_owned()),
            source_links: Vec::new(),
            playback_reports: Vec::new(),
            duration_secs: Some(300.0),
            format: "AIFF".to_owned(),
            detected_container: Some("AIFF".to_owned()),
            extension_mismatch: false,
            codec: Some("PCM".to_owned()),
            sample_rate_hz: Some(44_100),
            bit_depth: Some(16),
            bitrate_kbps: Some(1411),
            bitrate_kind: Some("pcm_calculated".to_owned()),
            channels: Some(2),
            has_artwork: false,
            integrated_lufs: None,
            true_peak_dbtp: None,
            replay_gain_db: None,
            legacy_artwork_data_url: None,
            original_genres: vec![genre.to_owned()],
            previous_original_genres: None,
            source_tags_changed: false,
            approved_genre_id: None,
            swipe_deferred: false,
            availability: TrackAvailability::Available,
            file_size: 40_000_000,
            modified_ms: None,
        }
    }

    #[test]
    fn decodes_rekordbox_file_locations_with_spaces_and_unicode() {
        assert_eq!(
            decode_rekordbox_location(
                "file://localhost/Users/dj/Music/Bj%C3%B6rk%20-%20Test%20Track.aiff"
            ),
            Some("/Users/dj/Music/Björk - Test Track.aiff".to_owned())
        );
        assert_eq!(
            decode_rekordbox_location("file://localhost/C:/Music/Track%201.mp3"),
            Some("C:/Music/Track 1.mp3".to_owned())
        );
        assert_eq!(
            decode_rekordbox_location("file://localhostsoundcloud:tracks:1044057805"),
            None
        );
        assert_eq!(
            decode_rekordbox_location("file://localhostapple-music:tracks:1462072342"),
            None
        );
    }

    #[test]
    fn parses_xml_computes_diffs_and_exports_preserving_cues() {
        let dir = std::env::temp_dir().join("gordium-rb-tests");
        let _ = fs::create_dir_all(&dir);
        let uid = uuid::Uuid::new_v4();
        let xml_path = dir.join(format!("source-{uid}.xml"));
        let export_path = dir.join(format!("export-{uid}.xml"));

        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DJ_PLAYLISTS Version="1.0.0">
  <COLLECTION Entries="1">
    <TRACK TrackID="1" Name="Rosen Sind Rot" Artist="Kalte Liebe" Genre="Hard Techno" Year="2025" AverageBpm="140.00" Tonality="7A" Label="VNR" Location="file://localhost/music/rosen.aiff">
      <TEMPO Inizio="0.100" Bpm="140.00" Metro="4/4" Battito="1"/>
      <POSITION_MARK Name="Drop" Type="0" Start="32.500" Num="0"/>
    </TRACK>
  </COLLECTION>
</DJ_PLAYLISTS>"#;
        fs::write(&xml_path, xml).unwrap();

        let parsed = parse_rekordbox_xml(&xml_path).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].genre.as_deref(), Some("Hard Techno"));
        assert!(parsed[0].raw_children_xml.contains("POSITION_MARK"));

        let gt = sample_track(
            "t1",
            "/music/rosen.aiff",
            "Rosen Sind Rot",
            "Kalte Liebe",
            "Techno",
        );
        let report = compute_rekordbox_diff(
            &xml_path.to_string_lossy(),
            &parsed,
            std::slice::from_ref(&gt),
            &[],
        );
        assert_eq!(report.matched_count, 1);
        assert_eq!(report.diff_tracks.len(), 1);
        assert!(
            report.diff_tracks[0]
                .diffs
                .iter()
                .any(|d| d.field == "genre")
        );
        assert!(report.diff_tracks[0].diffs.iter().any(|d| d.field == "bpm"));

        let exp = export_rekordbox_xml(Some(&xml_path), &export_path, &[gt], &[]).unwrap();
        assert_eq!(exp.exported_tracks, 1);
        assert_eq!(exp.preserved_cues_tracks, 1);

        let exported_text = fs::read_to_string(&export_path).unwrap();
        assert!(exported_text.contains("Genre=\"Techno\""));
        assert!(exported_text.contains("POSITION_MARK"));

        let _ = fs::remove_file(&xml_path);
        let _ = fs::remove_file(&export_path);
    }

    #[test]
    fn relinks_missing_wav_to_aiff_and_preserves_track_id_cues_and_playlists() {
        let dir = std::env::temp_dir().join("gordium-rb-relink-tests");
        let _ = fs::create_dir_all(&dir);
        let uid = uuid::Uuid::new_v4();
        let xml_path = dir.join(format!("source-{uid}.xml"));
        let export_path = dir.join(format!("export-{uid}.xml"));
        let missing_wav = dir.join(format!("track-{uid}.wav"));
        let converted_aiff = dir.join(format!("track-{uid}.aiff"));
        let wav_loc = encode_rekordbox_location(&missing_wav.to_string_lossy());

        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<DJ_PLAYLISTS Version="1.0.0">
  <COLLECTION Entries="3">
    <TRACK TrackID="987654" Name="Hush Hush" Artist="DBBD" Genre="Hard Techno" AverageBpm="161.00" Tonality="5A" Location="{wav_loc}">
      <TEMPO Inizio="0.050" Bpm="161.00" Metro="4/4" Battito="1"/>
      <POSITION_MARK Name="Cue 1" Type="0" Start="16.000" Num="0"/>
    </TRACK>
    <TRACK TrackID="111" Name="Untouched Local" Artist="DJ Keep" Genre="House" Location="file://localhost/other/keep.mp3"/>
    <TRACK TrackID="2000000" Name="Streaming Track" Artist="Cloud Artist" Location="file://localhostsoundcloud:tracks:999"/>
  </COLLECTION>
  <PLAYLISTS>
    <NODE Type="0" Name="ROOT" Count="1">
      <NODE Name="Peak Set" Type="1" KeyType="0" Entries="2">
        <TRACK Key="987654"/>
        <TRACK Key="111"/>
      </NODE>
    </NODE>
  </PLAYLISTS>
</DJ_PLAYLISTS>"#
        );
        fs::write(&xml_path, xml).unwrap();

        let parsed = parse_rekordbox_xml(&xml_path).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].track_id.as_deref(), Some("987654"));
        assert_eq!(parsed[0].format.as_deref(), Some("WAV"));
        assert!(!parsed[0].file_exists);

        let gt = sample_track(
            "t-conv",
            &converted_aiff.to_string_lossy(),
            "Hush Hush",
            "DBBD",
            "Hard Groove",
        );
        let gt_new = sample_track(
            "t-new",
            &dir.join(format!("fresh-{uid}.aiff")).to_string_lossy(),
            "Fresh Track",
            "New DJ",
            "Techno",
        );

        let report = compute_rekordbox_diff(
            &xml_path.to_string_lossy(),
            &parsed,
            &[gt.clone(), gt_new.clone()],
            &[],
        );
        assert_eq!(report.matched_count, 1);
        assert_eq!(report.format_converted_count, 1);
        assert_eq!(report.diff_tracks.len(), 1);
        assert_eq!(report.gordium_only_count, 1);
        assert_eq!(report.gordium_only_tracks.len(), 1);
        assert_eq!(
            report.diff_tracks[0].converted_from_format.as_deref(),
            Some("WAV")
        );

        let exp = export_rekordbox_xml(Some(&xml_path), &export_path, &[gt, gt_new], &[]).unwrap();
        assert_eq!(exp.exported_tracks, 2);
        assert_eq!(exp.relinked_tracks, 1);
        assert_eq!(exp.preserved_cues_tracks, 1);
        assert_eq!(exp.passthrough_tracks, 2);
        assert!(exp.preserved_playlists);

        let exported_text = fs::read_to_string(&export_path).unwrap();
        assert!(exported_text.contains("<COLLECTION Entries=\"4\">"));
        assert!(exported_text.contains("TrackID=\"987654\""));
        assert!(exported_text.contains("TrackID=\"2000001\""));
        assert!(exported_text.contains("Kind=\"AIFF File\""));
        assert!(exported_text.contains(".aiff\""));
        assert!(exported_text.contains("Name=\"Untouched Local\""));
        assert!(exported_text.contains("Name=\"Streaming Track\""));
        assert!(exported_text.contains("POSITION_MARK"));
        assert!(exported_text.contains("Name=\"Peak Set\""));
        assert!(exported_text.contains("<TRACK Key=\"987654\"/>"));
        assert!(exported_text.contains("<TRACK Key=\"111\"/>"));

        let _ = fs::remove_file(&xml_path);
        let _ = fs::remove_file(&export_path);
    }
}
