use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use super::model::{DuplicateGroupView, DuplicateMatchKind, TrackAvailability, TrackRecord};

const FINGERPRINT_SAMPLE_BYTES: usize = 64 * 1024;
const DURATION_MATCH_TOLERANCE_SECS: f64 = 3.0;

fn fnv1a_128_update(mut hash: u128, bytes: &[u8]) -> u128 {
    const FNV_PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    for &b in bytes {
        hash ^= u128::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Computes a fast 128-bit content fingerprint over file size + head/middle/tail 64 KB chunks.
fn compute_file_fingerprint(path: &Path, file_size: u64) -> Option<u128> {
    const FNV_OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    let mut file = File::open(path).ok()?;
    let mut hash = fnv1a_128_update(FNV_OFFSET, &file_size.to_le_bytes());
    let mut buf = vec![0u8; FINGERPRINT_SAMPLE_BYTES];

    // Head chunk
    let n_head = file.read(&mut buf).ok()?;
    hash = fnv1a_128_update(hash, &buf[..n_head]);

    if file_size > (FINGERPRINT_SAMPLE_BYTES as u64) * 2 {
        // Middle chunk
        let mid_pos = (file_size / 2).saturating_sub((FINGERPRINT_SAMPLE_BYTES / 2) as u64);
        file.seek(SeekFrom::Start(mid_pos)).ok()?;
        let n_mid = file.read(&mut buf).ok()?;
        hash = fnv1a_128_update(hash, &buf[..n_mid]);
    }

    if file_size > FINGERPRINT_SAMPLE_BYTES as u64 {
        // Tail chunk
        let tail_pos = file_size.saturating_sub(FINGERPRINT_SAMPLE_BYTES as u64);
        file.seek(SeekFrom::Start(tail_pos)).ok()?;
        let n_tail = file.read(&mut buf).ok()?;
        hash = fnv1a_128_update(hash, &buf[..n_tail]);
    }

    Some(hash)
}

fn normalize_text_tokens(raw: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in raw.chars() {
        if ch == '\'' || ch == '\u{2019}' {
            continue;
        }
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                current.push(lower);
            }
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    // Strip leading vinyl/track number token (e.g. "01", "a1", "b2").
    if let Some(first) = tokens.first() {
        let is_track_num = first.len() <= 3 && first.chars().all(|c| c.is_ascii_digit());
        let is_vinyl_side = first.len() == 2
            && matches!(first.as_bytes()[0], b'a'..=b'd')
            && first.as_bytes()[1].is_ascii_digit();
        if (is_track_num || is_vinyl_side) && tokens.len() > 1 {
            tokens.remove(0);
        }
    }
    tokens
}

fn strip_noise_tokens(tokens: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        let next = tokens.get(i + 1).map(String::as_str);
        // Multi-word noise phrases.
        if (t == "official" && matches!(next, Some("video" | "audio" | "visualizer")))
            || (t == "lyric" && next == Some("video"))
            || (t == "free" && matches!(next, Some("download" | "dl")))
            || (t == "out" && next == Some("now"))
        {
            i += 2;
            continue;
        }
        if t == "official"
            && next == Some("music")
            && tokens.get(i + 2).map(String::as_str) == Some("video")
        {
            i += 3;
            continue;
        }
        // Single-word noise tokens.
        if matches!(t, "premiere" | "premieres" | "kbps") {
            i += 1;
            continue;
        }
        // Skip catalog-like alphanumeric tokens only when they match 2-6 letters + 2-5 digits (e.g. vnr053).
        if is_catalog_code_token(t) {
            i += 1;
            continue;
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    // Collapse repeated 1-3 word prefix (e.g. "kalte liebe kalte liebe rosen sind rot").
    for len in (1..=3).rev() {
        if out.len() >= len * 2 && out[..len] == out[len..len * 2] {
            return out[len..].to_vec();
        }
    }
    out
}

fn is_catalog_code_token(token: &str) -> bool {
    let bytes = token.as_bytes();
    let split = bytes.iter().position(|b| b.is_ascii_digit());
    let Some(idx) = split else {
        return false;
    };
    let letters = &bytes[..idx];
    let digits = &bytes[idx..];
    (2..=6).contains(&letters.len())
        && (2..=5).contains(&digits.len())
        && letters.iter().all(|b| b.is_ascii_alphabetic())
        && digits.iter().all(|b| b.is_ascii_digit())
}

fn normalized_track_key(track: &TrackRecord) -> Option<String> {
    let stem = Path::new(&track.filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&track.filename);
    let raw = match (
        track.artist.as_deref().map(str::trim),
        track.title.as_deref().map(str::trim),
    ) {
        (Some(a), Some(t)) if !a.is_empty() && !t.is_empty() => format!("{a} {t}"),
        (_, Some(t)) if !t.is_empty() => t.to_owned(),
        _ => stem.to_owned(),
    };
    let tokens = strip_noise_tokens(normalize_text_tokens(&raw));
    let key = tokens.join(" ");
    if key.len() < 4 || matches!(key.as_str(), "unknown" | "untitled" | "track" | "audio") {
        return None;
    }
    Some(key)
}

fn format_quality_rank(format: &str) -> u8 {
    match format.to_ascii_uppercase().as_str() {
        "AIFF" | "AIF" | "FLAC" => 4,
        "WAV" => 3,
        "MP3" | "M4A" | "AAC" => 2,
        _ => 1,
    }
}

fn compare_track_quality_desc(a: &TrackRecord, b: &TrackRecord) -> std::cmp::Ordering {
    format_quality_rank(&b.format)
        .cmp(&format_quality_rank(&a.format))
        .then_with(|| {
            b.bitrate_kbps
                .unwrap_or(0)
                .cmp(&a.bitrate_kbps.unwrap_or(0))
        })
        .then_with(|| {
            b.sample_rate_hz
                .unwrap_or(0)
                .cmp(&a.sample_rate_hz.unwrap_or(0))
        })
        .then_with(|| {
            b.approved_genre_id
                .is_some()
                .cmp(&a.approved_genre_id.is_some())
        })
        .then_with(|| b.has_artwork.cmp(&a.has_artwork))
        .then_with(|| a.canonical_path.len().cmp(&b.canonical_path.len()))
        .then_with(|| a.canonical_path.cmp(&b.canonical_path))
}

fn durations_compatible(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(da), Some(db)) if da > 0.0 && db > 0.0 => {
            (da - db).abs() <= DURATION_MATCH_TOLERANCE_SECS
        }
        _ => true,
    }
}

fn display_label_for_track(track: &TrackRecord) -> String {
    match (
        track.artist.as_deref().map(str::trim),
        track.title.as_deref().map(str::trim),
    ) {
        (Some(a), Some(t)) if !a.is_empty() && !t.is_empty() => format!("{a} — {t}"),
        (_, Some(t)) if !t.is_empty() => t.to_owned(),
        _ => track.filename.clone(),
    }
}

/// Analyzes available tracks for exact-file duplicates (size + fast fingerprint)
/// and probable same-track duplicates across formats (normalized artist/title + duration).
pub fn analyze_duplicates(tracks: &[TrackRecord]) -> Vec<DuplicateGroupView> {
    let available: Vec<&TrackRecord> = tracks
        .iter()
        .filter(|t| t.availability == TrackAvailability::Available)
        .collect();

    let mut groups: Vec<DuplicateGroupView> = Vec::new();
    let mut exact_grouped_ids: HashSet<String> = HashSet::new();

    // Stage 1: Exact file content duplicates grouped by file_size then fast fingerprint.
    let mut by_size: HashMap<u64, Vec<&TrackRecord>> = HashMap::new();
    for track in &available {
        if track.file_size > 0 {
            by_size.entry(track.file_size).or_default().push(*track);
        }
    }

    for (size, bucket) in by_size {
        if bucket.len() < 2 {
            continue;
        }
        let mut by_fp: HashMap<u128, Vec<&TrackRecord>> = HashMap::new();
        for track in bucket {
            if let Some(fp) = compute_file_fingerprint(Path::new(&track.canonical_path), size) {
                by_fp.entry(fp).or_default().push(track);
            }
        }
        for (fp, mut dupes) in by_fp {
            if dupes.len() < 2 {
                continue;
            }
            dupes.sort_by(|a, b| compare_track_quality_desc(a, b));
            let recommended_keep_id = dupes[0].id.clone();
            let label = display_label_for_track(dupes[0]);
            let track_ids: Vec<String> = dupes.iter().map(|t| t.id.clone()).collect();
            for id in &track_ids {
                exact_grouped_ids.insert(id.clone());
            }
            groups.push(DuplicateGroupView {
                id: format!("exact:{size}:{fp:032x}"),
                kind: DuplicateMatchKind::ExactFile,
                label,
                reason: "Identical file size and audio content fingerprint".to_owned(),
                track_ids,
                recommended_keep_id,
            });
        }
    }

    // Stage 2: Same track across formats/copies (normalized artist/title + compatible duration).
    let mut by_key: HashMap<String, Vec<&TrackRecord>> = HashMap::new();
    for track in &available {
        if exact_grouped_ids.contains(&track.id) {
            continue;
        }
        if let Some(key) = normalized_track_key(track) {
            by_key.entry(key).or_default().push(*track);
        }
    }

    for (key, bucket) in by_key {
        if bucket.len() < 2 {
            continue;
        }
        let mut clusters: Vec<Vec<&TrackRecord>> = Vec::new();
        for track in bucket {
            if let Some(cluster) = clusters
                .iter_mut()
                .find(|c| durations_compatible(c[0].duration_secs, track.duration_secs))
            {
                cluster.push(track);
            } else {
                clusters.push(vec![track]);
            }
        }
        for (idx, mut cluster) in clusters.into_iter().enumerate() {
            if cluster.len() < 2 {
                continue;
            }
            cluster.sort_by(|a, b| compare_track_quality_desc(a, b));
            let recommended_keep_id = cluster[0].id.clone();
            let label = display_label_for_track(cluster[0]);
            let track_ids: Vec<String> = cluster.iter().map(|t| t.id.clone()).collect();
            groups.push(DuplicateGroupView {
                id: format!("track:{key}:{idx}"),
                kind: DuplicateMatchKind::SameTrack,
                label,
                reason: "Matching artist/title and duration (different format or copy)".to_owned(),
                track_ids,
                recommended_keep_id,
            });
        }
    }

    groups.sort_by(|a, b| {
        let rank = |k: DuplicateMatchKind| match k {
            DuplicateMatchKind::ExactFile => 0u8,
            DuplicateMatchKind::SameTrack => 1u8,
        };
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then_with(|| b.track_ids.len().cmp(&a.track_ids.len()))
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });

    groups
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn make_track(
        id: &str,
        path: &str,
        filename: &str,
        format: &str,
        artist: Option<&str>,
        title: Option<&str>,
        duration_secs: Option<f64>,
        file_size: u64,
        bitrate_kbps: Option<u32>,
    ) -> TrackRecord {
        TrackRecord {
            id: id.to_owned(),
            canonical_path: path.to_owned(),
            root_id: "r1".to_owned(),
            filename: filename.to_owned(),
            folder_path: "/music".to_owned(),
            title: title.map(str::to_owned),
            artist: artist.map(str::to_owned),
            mix: None,
            release_album: None,
            label: None,
            year: None,
            bpm: None,
            musical_key: None,
            source_links: Vec::new(),
            playback_reports: Vec::new(),
            duration_secs,
            format: format.to_owned(),
            detected_container: None,
            extension_mismatch: false,
            codec: None,
            sample_rate_hz: Some(44_100),
            bit_depth: None,
            bitrate_kbps,
            bitrate_kind: None,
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
            file_size,
            modified_ms: None,
        }
    }

    #[test]
    fn detects_exact_file_duplicates_by_size_and_fingerprint() {
        let dir = std::env::temp_dir().join("gordium-dup-tests");
        let _ = fs::create_dir_all(&dir);
        let uid = uuid::Uuid::new_v4();
        let p1 = dir.join(format!("a-{uid}.mp3"));
        let p2 = dir.join(format!("b-{uid}.mp3"));
        let payload = vec![42u8; 4096];
        fs::write(&p1, &payload).unwrap();
        fs::write(&p2, &payload).unwrap();

        let t1 = make_track(
            "t1",
            &p1.to_string_lossy(),
            "a.mp3",
            "MP3",
            Some("Artist A"),
            Some("Song One"),
            Some(200.0),
            payload.len() as u64,
            Some(320),
        );
        let t2 = make_track(
            "t2",
            &p2.to_string_lossy(),
            "b.mp3",
            "MP3",
            Some("Artist A"),
            Some("Song One"),
            Some(200.0),
            payload.len() as u64,
            Some(320),
        );

        let groups = analyze_duplicates(&[t1, t2]);
        let _ = fs::remove_file(&p1);
        let _ = fs::remove_file(&p2);

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].kind, DuplicateMatchKind::ExactFile);
        assert_eq!(groups[0].track_ids.len(), 2);
    }

    #[test]
    fn detects_same_track_across_formats_and_prefers_lossless_aiff() {
        let t_mp3 = make_track(
            "t-mp3",
            "/music/kalte-liebe-rosen.mp3",
            "kalte-liebe-rosen.mp3",
            "MP3",
            Some("KALTE LIEBE"),
            Some("Kalte Liebe - Rosen Sind Rot VNR053"),
            Some(245.0),
            9_000_000,
            Some(320),
        );
        let t_aiff = make_track(
            "t-aiff",
            "/music/kalte-liebe-rosen.aiff",
            "kalte-liebe-rosen.aiff",
            "AIFF",
            Some("Kalte Liebe"),
            Some("Rosen Sind Rot"),
            Some(245.4),
            43_000_000,
            Some(1411),
        );

        let groups = analyze_duplicates(&[t_mp3, t_aiff]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].kind, DuplicateMatchKind::SameTrack);
        assert_eq!(groups[0].recommended_keep_id, "t-aiff");
    }

    #[test]
    fn does_not_group_different_duration_mixes() {
        let radio = make_track(
            "t-radio",
            "/music/track-radio.mp3",
            "track-radio.mp3",
            "MP3",
            Some("Artist X"),
            Some("Track Name"),
            Some(180.0),
            7_000_000,
            Some(320),
        );
        let extended = make_track(
            "t-ext",
            "/music/track-ext.mp3",
            "track-ext.mp3",
            "MP3",
            Some("Artist X"),
            Some("Track Name"),
            Some(390.0),
            15_000_000,
            Some(320),
        );

        let groups = analyze_duplicates(&[radio, extended]);
        assert!(groups.is_empty(), "expected no duplicates, got {groups:?}");
    }
}
