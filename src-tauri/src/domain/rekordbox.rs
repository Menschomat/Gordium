use std::collections::HashMap;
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
    pub canonical_path: String,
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
    pub id3_locked: bool,
    pub canonical_path: String,
    pub diffs: Vec<RekordboxFieldDiff>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RekordboxScanReport {
    pub xml_path: String,
    pub rekordbox_track_count: usize,
    pub matched_count: usize,
    pub in_sync_count: usize,
    pub diff_tracks: Vec<RekordboxTrackDiff>,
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

fn extract_track_from_start(start: &BytesStart<'_>) -> Option<RekordboxTrack> {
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

    Some(RekordboxTrack {
        canonical_path,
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

fn serialize_empty_child(e: &BytesStart<'_>) -> String {
    let name_q = e.name();
    let name = String::from_utf8_lossy(name_q.as_ref());
    let mut out = format!("<{name}");
    for attr in e.attributes().flatten() {
        let k = String::from_utf8_lossy(attr.key.as_ref());
        if let Ok(v) = attr.normalized_value(quick_xml::XmlVersion::Explicit1_0) {
            out.push_str(&format!(" {k}=\"{}\"", escape(v.as_ref())));
        }
    }
    out.push_str("/>");
    out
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

    let mut matched_count = 0usize;
    let mut in_sync_count = 0usize;
    let mut gordium_only_count = 0usize;
    let mut diff_tracks = Vec::new();

    for gt in gordium_tracks {
        let Some(rt) = rb_by_path.get(gt.canonical_path.as_str()) else {
            gordium_only_count += 1;
            continue;
        };
        matched_count += 1;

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

        if diffs.is_empty() {
            in_sync_count += 1;
        } else {
            diff_tracks.push(RekordboxTrackDiff {
                track_id: gt.id.clone(),
                filename: gt.filename.clone(),
                format: gt.format.clone(),
                id3_locked: !is_id3_standard_format(&gt.format),
                canonical_path: gt.canonical_path.clone(),
                diffs,
            });
        }
    }

    diff_tracks.sort_by_key(|a| a.filename.to_lowercase());

    let rekordbox_only_count = rb_tracks.len().saturating_sub(matched_count);

    RekordboxScanReport {
        xml_path: xml_path.to_owned(),
        rekordbox_track_count: rb_tracks.len(),
        matched_count,
        in_sync_count,
        diff_tracks,
        rekordbox_only_count,
        gordium_only_count,
    }
}

/// Exports Gordium's library to a Rekordbox-compatible XML file, preserving any
/// `<TEMPO>` and `<POSITION_MARK>` children from `source_xml_path` for matched tracks.
pub fn export_rekordbox_xml(
    source_xml_path: Option<&Path>,
    output_path: &Path,
    gordium_tracks: &[TrackRecord],
    genres: &[GenreNode],
) -> Result<RekordboxExportReport, String> {
    let source_children: HashMap<String, String> = source_xml_path
        .and_then(|p| parse_rekordbox_xml(p).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|t| !t.raw_children_xml.is_empty())
        .map(|t| (t.canonical_path, t.raw_children_xml))
        .collect();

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
        .and_then(|_| writeln!(out, "  <COLLECTION Entries=\"{}\">", gordium_tracks.len()))
        .map_err(|e| format!("Failed to write Rekordbox XML header: {e}"))?;

    let mut preserved_cues_tracks = 0usize;

    for (idx, track) in gordium_tracks.iter().enumerate() {
        let track_num = idx + 1;
        let name = track.title.as_deref().unwrap_or(&track.filename);
        let artist = track.artist.as_deref().unwrap_or("");
        let album = track.release_album.as_deref().unwrap_or("");
        let genre = effective_gordium_genre_name(track, &genre_by_id).unwrap_or_default();
        let label = track.label.as_deref().unwrap_or("");
        let key = track.musical_key.as_deref().unwrap_or("");
        let year = track.year.map(|y| y.to_string()).unwrap_or_default();
        let bpm = track.bpm.map(format_bpm).unwrap_or_default();
        let total_time = track
            .duration_secs
            .map(|d| (d.round().max(0.0) as u64).to_string())
            .unwrap_or_default();
        let location = encode_rekordbox_location(&track.canonical_path);

        write!(
            out,
            "    <TRACK TrackID=\"{track_num}\" Name=\"{}\" Artist=\"{}\" Album=\"{}\" Genre=\"{}\" Label=\"{}\" Year=\"{}\" AverageBpm=\"{}\" Tonality=\"{}\" TotalTime=\"{}\" Size=\"{}\" Location=\"{}\"",
            escape(name),
            escape(artist),
            escape(album),
            escape(&genre),
            escape(label),
            escape(&year),
            escape(&bpm),
            escape(key),
            escape(&total_time),
            track.file_size,
            escape(&location)
        )
        .map_err(|e| format!("Failed to write Rekordbox XML track: {e}"))?;

        if let Some(children) = source_children.get(&track.canonical_path) {
            preserved_cues_tracks += 1;
            writeln!(out, ">\n      {children}\n    </TRACK>")
                .map_err(|e| format!("Failed to write Rekordbox XML cues: {e}"))?;
        } else {
            writeln!(out, "/>")
                .map_err(|e| format!("Failed to finish Rekordbox XML track: {e}"))?;
        }
    }

    writeln!(out, "  </COLLECTION>")
        .and_then(|_| writeln!(out, "  <PLAYLISTS>"))
        .and_then(|_| writeln!(out, "    <NODE Type=\"0\" Name=\"ROOT\" Count=\"0\"/>"))
        .and_then(|_| writeln!(out, "  </PLAYLISTS>"))
        .and_then(|_| writeln!(out, "</DJ_PLAYLISTS>"))
        .and_then(|_| out.flush())
        .map_err(|e| format!("Failed to finalize Rekordbox XML: {e}"))?;

    drop(out);
    fs::rename(&tmp_path, output_path)
        .map_err(|e| format!("Failed to replace Rekordbox XML file: {e}"))?;

    Ok(RekordboxExportReport {
        output_path: output_path.to_string_lossy().into_owned(),
        exported_tracks: gordium_tracks.len(),
        preserved_cues_tracks,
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
            artwork_data_url: None,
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
}
