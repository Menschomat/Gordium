use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, Transaction, params};

use super::super::model::{
    GenreNode, GenreRule, ImportRoot, LibraryState, LoudnessSettings, PlaybackReport,
    PlaybackReportStatus, RekordboxSettings, RuleKind, SCHEMA_VERSION, SourceLink, SourceLinkKind,
    TrackAvailability, TrackRecord,
};

const DB_SCHEMA_VERSION: u32 = 2;
const PARAM_REKORDBOX: &str = "rekordbox";
const PARAM_LOUDNESS: &str = "loudness";

pub struct SqliteDb {
    conn: Connection,
}

fn source_link_kind_to_str(kind: SourceLinkKind) -> &'static str {
    match kind {
        SourceLinkKind::Search => "search",
        SourceLinkKind::ExactRecording => "exact_recording",
        SourceLinkKind::RelatedVersion => "related_version",
    }
}

fn source_link_kind_from_str(s: &str) -> SourceLinkKind {
    match s {
        "exact_recording" => SourceLinkKind::ExactRecording,
        "related_version" => SourceLinkKind::RelatedVersion,
        _ => SourceLinkKind::Search,
    }
}

fn playback_status_to_str(status: PlaybackReportStatus) -> &'static str {
    match status {
        PlaybackReportStatus::NotTested => "not_tested",
        PlaybackReportStatus::PlayedOk => "played_ok",
        PlaybackReportStatus::FailedToLoad => "failed_to_load",
        PlaybackReportStatus::PlaybackIssue => "playback_issue",
    }
}

fn playback_status_from_str(s: &str) -> PlaybackReportStatus {
    match s {
        "played_ok" => PlaybackReportStatus::PlayedOk,
        "failed_to_load" => PlaybackReportStatus::FailedToLoad,
        "playback_issue" => PlaybackReportStatus::PlaybackIssue,
        _ => PlaybackReportStatus::NotTested,
    }
}

fn rule_kind_to_str(kind: RuleKind) -> &'static str {
    match kind {
        RuleKind::Alias => "alias",
        RuleKind::BroadMapping => "broad_mapping",
    }
}

fn rule_kind_from_str(s: &str) -> RuleKind {
    match s {
        "broad_mapping" => RuleKind::BroadMapping,
        _ => RuleKind::Alias,
    }
}

fn availability_to_cols(av: &TrackAvailability) -> (&'static str, Option<&str>) {
    match av {
        TrackAvailability::Available => ("available", None),
        TrackAvailability::Offline => ("offline", None),
        TrackAvailability::Unreadable { reason } => ("unreadable", Some(reason.as_str())),
    }
}

fn availability_from_cols(status: &str, reason: Option<String>) -> TrackAvailability {
    match status {
        "offline" => TrackAvailability::Offline,
        "unreadable" => TrackAvailability::Unreadable {
            reason: reason.unwrap_or_else(|| "Unreadable audio file.".to_owned()),
        },
        _ => TrackAvailability::Available,
    }
}

fn upsert_track(tx: &Transaction<'_>, track: &TrackRecord) -> Result<(), String> {
    let original_genres_json = serde_json::to_string(&track.original_genres)
        .map_err(|e| format!("Failed to serialize original_genres: {e}"))?;
    let previous_original_genres_json = match track.previous_original_genres {
        Some(ref prev) => Some(
            serde_json::to_string(prev)
                .map_err(|e| format!("Failed to serialize previous_original_genres: {e}"))?,
        ),
        None => None,
    };
    let (av_status, av_reason) = availability_to_cols(&track.availability);

    tx.execute(
        "INSERT INTO tracks (
            id, canonical_path, root_id, filename, folder_path, title, artist, mix,
            release_album, label, year, bpm, musical_key, duration_secs, format,
            detected_container, extension_mismatch, codec, sample_rate_hz, bit_depth,
            bitrate_kbps, bitrate_kind, channels, has_artwork, integrated_lufs,
            true_peak_dbtp, replay_gain_db, original_genres_json,
            previous_original_genres_json, source_tags_changed, approved_genre_id,
            swipe_deferred, availability_status, availability_reason, file_size, modified_ms
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
            ?9, ?10, ?11, ?12, ?13, ?14, ?15,
            ?16, ?17, ?18, ?19, ?20,
            ?21, ?22, ?23, ?24, ?25,
            ?26, ?27, ?28,
            ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36
        )
        ON CONFLICT(id) DO UPDATE SET
            canonical_path = excluded.canonical_path,
            root_id = excluded.root_id,
            filename = excluded.filename,
            folder_path = excluded.folder_path,
            title = excluded.title,
            artist = excluded.artist,
            mix = excluded.mix,
            release_album = excluded.release_album,
            label = excluded.label,
            year = excluded.year,
            bpm = excluded.bpm,
            musical_key = excluded.musical_key,
            duration_secs = excluded.duration_secs,
            format = excluded.format,
            detected_container = excluded.detected_container,
            extension_mismatch = excluded.extension_mismatch,
            codec = excluded.codec,
            sample_rate_hz = excluded.sample_rate_hz,
            bit_depth = excluded.bit_depth,
            bitrate_kbps = excluded.bitrate_kbps,
            bitrate_kind = excluded.bitrate_kind,
            channels = excluded.channels,
            has_artwork = excluded.has_artwork,
            integrated_lufs = excluded.integrated_lufs,
            true_peak_dbtp = excluded.true_peak_dbtp,
            replay_gain_db = excluded.replay_gain_db,
            original_genres_json = excluded.original_genres_json,
            previous_original_genres_json = excluded.previous_original_genres_json,
            source_tags_changed = excluded.source_tags_changed,
            approved_genre_id = excluded.approved_genre_id,
            swipe_deferred = excluded.swipe_deferred,
            availability_status = excluded.availability_status,
            availability_reason = excluded.availability_reason,
            file_size = excluded.file_size,
            modified_ms = excluded.modified_ms",
        params![
            track.id,
            track.canonical_path,
            track.root_id,
            track.filename,
            track.folder_path,
            track.title,
            track.artist,
            track.mix,
            track.release_album,
            track.label,
            track.year,
            track.bpm.map(f64::from),
            track.musical_key,
            track.duration_secs,
            track.format,
            track.detected_container,
            i32::from(track.extension_mismatch),
            track.codec,
            track.sample_rate_hz,
            track.bit_depth.map(u32::from),
            track.bitrate_kbps,
            track.bitrate_kind,
            track.channels.map(u32::from),
            i32::from(track.has_artwork),
            track.integrated_lufs,
            track.true_peak_dbtp,
            track.replay_gain_db,
            original_genres_json,
            previous_original_genres_json,
            i32::from(track.source_tags_changed),
            track.approved_genre_id,
            i32::from(track.swipe_deferred),
            av_status,
            av_reason,
            track.file_size as i64,
            track.modified_ms.map(|v| v as i64),
        ],
    )
    .map_err(|e| format!("Failed to save track {}: {e}", track.id))?;

    tx.execute(
        "DELETE FROM track_source_links WHERE track_id = ?1",
        params![track.id],
    )
    .map_err(|e| format!("Failed to clear source links for track {}: {e}", track.id))?;
    for link in &track.source_links {
        tx.execute(
            "INSERT INTO track_source_links (id, track_id, provider, url, kind, label)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                link.id,
                track.id,
                link.provider,
                link.url,
                source_link_kind_to_str(link.kind),
                link.label,
            ],
        )
        .map_err(|e| format!("Failed to save source link {}: {e}", link.id))?;
    }

    tx.execute(
        "DELETE FROM track_playback_reports WHERE track_id = ?1",
        params![track.id],
    )
    .map_err(|e| {
        format!(
            "Failed to clear playback reports for track {}: {e}",
            track.id
        )
    })?;
    for rep in &track.playback_reports {
        tx.execute(
            "INSERT INTO track_playback_reports (
                track_id, player_id, status, firmware, date, notes, file_size, modified_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                track.id,
                rep.player_id,
                playback_status_to_str(rep.status),
                rep.firmware,
                rep.date,
                rep.notes,
                rep.file_size as i64,
                rep.modified_ms.map(|v| v as i64),
            ],
        )
        .map_err(|e| {
            format!(
                "Failed to save playback report {}/{}: {e}",
                track.id, rep.player_id
            )
        })?;
    }

    Ok(())
}

fn upsert_root(tx: &Transaction<'_>, root: &ImportRoot) -> Result<(), String> {
    tx.execute(
        "INSERT INTO roots (id, path, added_at_ms) VALUES (?1, ?2, ?3)
         ON CONFLICT(id) DO UPDATE SET path = excluded.path, added_at_ms = excluded.added_at_ms",
        params![root.id, root.path, root.added_at_ms as i64],
    )
    .map_err(|e| format!("Failed to save root {}: {e}", root.id))?;
    Ok(())
}

fn upsert_genre(tx: &Transaction<'_>, genre: &GenreNode) -> Result<(), String> {
    tx.execute(
        "INSERT INTO genres (id, name, parent_id, sort_order) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET
             name = excluded.name,
             parent_id = excluded.parent_id,
             sort_order = excluded.sort_order",
        params![genre.id, genre.name, genre.parent_id, genre.sort_order],
    )
    .map_err(|e| format!("Failed to save genre {}: {e}", genre.id))?;
    Ok(())
}

fn upsert_rule(tx: &Transaction<'_>, rule: &GenreRule) -> Result<(), String> {
    tx.execute(
        "INSERT INTO rules (id, source_value, normalized_source, target_genre_id, kind)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET
             source_value = excluded.source_value,
             normalized_source = excluded.normalized_source,
             target_genre_id = excluded.target_genre_id,
             kind = excluded.kind",
        params![
            rule.id,
            rule.source_value,
            rule.normalized_source,
            rule.target_genre_id,
            rule_kind_to_str(rule.kind),
        ],
    )
    .map_err(|e| format!("Failed to save rule {}: {e}", rule.id))?;
    Ok(())
}

fn write_pinned_genres(tx: &Transaction<'_>, pinned_ids: &[String]) -> Result<(), String> {
    tx.execute("DELETE FROM pinned_genres", [])
        .map_err(|e| format!("Failed to clear pinned_genres: {e}"))?;
    for (idx, genre_id) in pinned_ids.iter().enumerate() {
        tx.execute(
            "INSERT INTO pinned_genres (position, genre_id) VALUES (?1, ?2)",
            params![idx as i64, genre_id],
        )
        .map_err(|e| format!("Failed to save pinned genre {genre_id}: {e}"))?;
    }
    Ok(())
}

fn write_rekordbox_param(tx: &Transaction<'_>, rb: &RekordboxSettings) -> Result<(), String> {
    let json = serde_json::to_string(rb)
        .map_err(|e| format!("Failed to serialize rekordbox parameter: {e}"))?;
    tx.execute(
        "INSERT INTO parameters (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![PARAM_REKORDBOX, json],
    )
    .map_err(|e| format!("Failed to save rekordbox parameter: {e}"))?;
    Ok(())
}

fn write_loudness_param(tx: &Transaction<'_>, loudness: &LoudnessSettings) -> Result<(), String> {
    let json = serde_json::to_string(loudness)
        .map_err(|e| format!("Failed to serialize loudness parameter: {e}"))?;
    tx.execute(
        "INSERT INTO parameters (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![PARAM_LOUDNESS, json],
    )
    .map_err(|e| format!("Failed to save loudness parameter: {e}"))?;
    Ok(())
}

impl SqliteDb {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create app data directory: {e}"))?;
        }
        let conn = Connection::open(db_path)
            .map_err(|e| format!("Failed to open SQLite database {}: {e}", db_path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))
            .map_err(|e| format!("Failed to configure SQLite busy timeout: {e}"))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )
        .map_err(|e| format!("Failed to configure SQLite pragmas: {e}"))?;

        let mut db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&mut self) -> Result<(), String> {
        let current_version: u32 = self
            .conn
            .query_row("PRAGMA user_version;", [], |row| row.get(0))
            .map_err(|e| format!("Failed to read SQLite schema version: {e}"))?;

        if current_version < 1 {
            let tx = self
                .conn
                .transaction()
                .map_err(|e| format!("Failed to begin schema transaction: {e}"))?;
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS parameters (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS roots (
                    id TEXT PRIMARY KEY,
                    path TEXT NOT NULL UNIQUE,
                    added_at_ms INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS genres (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    parent_id TEXT,
                    sort_order INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS pinned_genres (
                    position INTEGER PRIMARY KEY,
                    genre_id TEXT NOT NULL UNIQUE REFERENCES genres(id) ON DELETE CASCADE
                );
                CREATE TABLE IF NOT EXISTS rules (
                    id TEXT PRIMARY KEY,
                    source_value TEXT NOT NULL,
                    normalized_source TEXT NOT NULL,
                    target_genre_id TEXT NOT NULL REFERENCES genres(id) ON DELETE CASCADE,
                    kind TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS tracks (
                    id TEXT PRIMARY KEY,
                    canonical_path TEXT NOT NULL UNIQUE,
                    root_id TEXT NOT NULL,
                    filename TEXT NOT NULL,
                    folder_path TEXT NOT NULL,
                    title TEXT,
                    artist TEXT,
                    mix TEXT,
                    release_album TEXT,
                    label TEXT,
                    year INTEGER,
                    bpm REAL,
                    musical_key TEXT,
                    duration_secs REAL,
                    format TEXT NOT NULL,
                    detected_container TEXT,
                    extension_mismatch INTEGER NOT NULL DEFAULT 0,
                    codec TEXT,
                    sample_rate_hz INTEGER,
                    bit_depth INTEGER,
                    bitrate_kbps INTEGER,
                    bitrate_kind TEXT,
                    channels INTEGER,
                    has_artwork INTEGER NOT NULL DEFAULT 0,
                    original_genres_json TEXT NOT NULL DEFAULT '[]',
                    previous_original_genres_json TEXT,
                    source_tags_changed INTEGER NOT NULL DEFAULT 0,
                    approved_genre_id TEXT,
                    swipe_deferred INTEGER NOT NULL DEFAULT 0,
                    availability_status TEXT NOT NULL DEFAULT 'available',
                    availability_reason TEXT,
                    file_size INTEGER NOT NULL DEFAULT 0,
                    modified_ms INTEGER
                );
                CREATE INDEX IF NOT EXISTS idx_tracks_root_id ON tracks(root_id);
                CREATE INDEX IF NOT EXISTS idx_tracks_approved_genre_id ON tracks(approved_genre_id);
                CREATE INDEX IF NOT EXISTS idx_tracks_file_size ON tracks(file_size);
                CREATE INDEX IF NOT EXISTS idx_tracks_folder_path ON tracks(folder_path);
                CREATE TABLE IF NOT EXISTS track_source_links (
                    id TEXT PRIMARY KEY,
                    track_id TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                    provider TEXT NOT NULL,
                    url TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    label TEXT
                );
                CREATE INDEX IF NOT EXISTS idx_track_source_links_track_id ON track_source_links(track_id);
                CREATE TABLE IF NOT EXISTS track_playback_reports (
                    track_id TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                    player_id TEXT NOT NULL,
                    status TEXT NOT NULL,
                    firmware TEXT,
                    date TEXT NOT NULL,
                    notes TEXT,
                    file_size INTEGER NOT NULL DEFAULT 0,
                    modified_ms INTEGER,
                    PRIMARY KEY (track_id, player_id)
                );",
            )
            .map_err(|e| format!("Failed to initialize SQLite schema: {e}"))?;
            tx.execute_batch("PRAGMA user_version = 1;")
                .map_err(|e| format!("Failed to update SQLite user_version to 1: {e}"))?;
            tx.commit()
                .map_err(|e| format!("Failed to commit SQLite schema v1: {e}"))?;
        }

        if current_version < 2 {
            let tx = self
                .conn
                .transaction()
                .map_err(|e| format!("Failed to begin schema v2 migration transaction: {e}"))?;
            tx.execute_batch(
                "ALTER TABLE tracks ADD COLUMN integrated_lufs REAL;
                 ALTER TABLE tracks ADD COLUMN true_peak_dbtp REAL;
                 ALTER TABLE tracks ADD COLUMN replay_gain_db REAL;",
            )
            .map_err(|e| format!("Failed to migrate tracks schema to v2: {e}"))?;
            tx.execute_batch(&format!("PRAGMA user_version = {DB_SCHEMA_VERSION};"))
                .map_err(|e| format!("Failed to update SQLite user_version to 2: {e}"))?;
            tx.commit()
                .map_err(|e| format!("Failed to commit SQLite schema v2: {e}"))?;
        }

        Ok(())
    }

    pub fn load_state(&self) -> Result<LibraryState, String> {
        let mut roots = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, path, added_at_ms FROM roots ORDER BY added_at_ms, id")
                .map_err(|e| format!("Failed to query roots: {e}"))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(ImportRoot {
                        id: row.get(0)?,
                        path: row.get(1)?,
                        added_at_ms: row.get::<_, i64>(2)?.max(0) as u64,
                    })
                })
                .map_err(|e| format!("Failed to read roots: {e}"))?;
            for r in rows {
                roots.push(r.map_err(|e| format!("Failed to decode root row: {e}"))?);
            }
        }

        let mut genres = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, name, parent_id, sort_order FROM genres ORDER BY sort_order, id",
                )
                .map_err(|e| format!("Failed to query genres: {e}"))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(GenreNode {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        parent_id: row.get(2)?,
                        sort_order: row.get(3)?,
                    })
                })
                .map_err(|e| format!("Failed to read genres: {e}"))?;
            for g in rows {
                genres.push(g.map_err(|e| format!("Failed to decode genre row: {e}"))?);
            }
        }

        let mut pinned_genre_ids = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT genre_id FROM pinned_genres ORDER BY position")
                .map_err(|e| format!("Failed to query pinned_genres: {e}"))?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| format!("Failed to read pinned_genres: {e}"))?;
            for p in rows {
                pinned_genre_ids.push(p.map_err(|e| format!("Failed to decode pin row: {e}"))?);
            }
        }

        let mut rules = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, source_value, normalized_source, target_genre_id, kind FROM rules ORDER BY id",
                )
                .map_err(|e| format!("Failed to query rules: {e}"))?;
            let rows = stmt
                .query_map([], |row| {
                    let kind_str: String = row.get(4)?;
                    Ok(GenreRule {
                        id: row.get(0)?,
                        source_value: row.get(1)?,
                        normalized_source: row.get(2)?,
                        target_genre_id: row.get(3)?,
                        kind: rule_kind_from_str(&kind_str),
                    })
                })
                .map_err(|e| format!("Failed to read rules: {e}"))?;
            for r in rows {
                rules.push(r.map_err(|e| format!("Failed to decode rule row: {e}"))?);
            }
        }

        let mut links_by_track: HashMap<String, Vec<SourceLink>> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, track_id, provider, url, kind, label FROM track_source_links ORDER BY rowid",
                )
                .map_err(|e| format!("Failed to query track_source_links: {e}"))?;
            let rows = stmt
                .query_map([], |row| {
                    let track_id: String = row.get(1)?;
                    let kind_str: String = row.get(4)?;
                    Ok((
                        track_id,
                        SourceLink {
                            id: row.get(0)?,
                            provider: row.get(2)?,
                            url: row.get(3)?,
                            kind: source_link_kind_from_str(&kind_str),
                            label: row.get(5)?,
                        },
                    ))
                })
                .map_err(|e| format!("Failed to read track_source_links: {e}"))?;
            for item in rows {
                let (tid, link) =
                    item.map_err(|e| format!("Failed to decode source link row: {e}"))?;
                links_by_track.entry(tid).or_default().push(link);
            }
        }

        let mut reports_by_track: HashMap<String, Vec<PlaybackReport>> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT track_id, player_id, status, firmware, date, notes, file_size, modified_ms
                     FROM track_playback_reports ORDER BY player_id",
                )
                .map_err(|e| format!("Failed to query track_playback_reports: {e}"))?;
            let rows = stmt
                .query_map([], |row| {
                    let track_id: String = row.get(0)?;
                    let status_str: String = row.get(2)?;
                    Ok((
                        track_id,
                        PlaybackReport {
                            player_id: row.get(1)?,
                            status: playback_status_from_str(&status_str),
                            firmware: row.get(3)?,
                            date: row.get(4)?,
                            notes: row.get(5)?,
                            file_size: row.get::<_, i64>(6)?.max(0) as u64,
                            modified_ms: row.get::<_, Option<i64>>(7)?.map(|v| v.max(0) as u64),
                        },
                    ))
                })
                .map_err(|e| format!("Failed to read track_playback_reports: {e}"))?;
            for item in rows {
                let (tid, rep) =
                    item.map_err(|e| format!("Failed to decode playback report row: {e}"))?;
                reports_by_track.entry(tid).or_default().push(rep);
            }
        }

        let mut tracks = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT
                        id, canonical_path, root_id, filename, folder_path, title, artist, mix,
                        release_album, label, year, bpm, musical_key, duration_secs, format,
                        detected_container, extension_mismatch, codec, sample_rate_hz, bit_depth,
                        bitrate_kbps, bitrate_kind, channels, has_artwork, integrated_lufs,
                        true_peak_dbtp, replay_gain_db, original_genres_json,
                        previous_original_genres_json, source_tags_changed, approved_genre_id,
                        swipe_deferred, availability_status, availability_reason, file_size, modified_ms
                     FROM tracks ORDER BY rowid",
                )
                .map_err(|e| format!("Failed to query tracks: {e}"))?;
            let rows = stmt
                .query_map([], |row| {
                    let id: String = row.get(0)?;
                    let orig_json: String = row.get(27)?;
                    let prev_json: Option<String> = row.get(28)?;
                    let av_status: String = row.get(32)?;
                    let av_reason: Option<String> = row.get(33)?;
                    let original_genres: Vec<String> =
                        serde_json::from_str(&orig_json).unwrap_or_default();
                    let previous_original_genres: Option<Vec<String>> =
                        prev_json.and_then(|s| serde_json::from_str(&s).ok());
                    Ok(TrackRecord {
                        id: id.clone(),
                        canonical_path: row.get(1)?,
                        root_id: row.get(2)?,
                        filename: row.get(3)?,
                        folder_path: row.get(4)?,
                        title: row.get(5)?,
                        artist: row.get(6)?,
                        mix: row.get(7)?,
                        release_album: row.get(8)?,
                        label: row.get(9)?,
                        year: row.get::<_, Option<u32>>(10)?,
                        bpm: row.get::<_, Option<f64>>(11)?.map(|v| v as f32),
                        musical_key: row.get(12)?,
                        source_links: Vec::new(),
                        playback_reports: Vec::new(),
                        duration_secs: row.get(13)?,
                        format: row.get(14)?,
                        detected_container: row.get(15)?,
                        extension_mismatch: row.get::<_, i32>(16)? != 0,
                        codec: row.get(17)?,
                        sample_rate_hz: row.get::<_, Option<u32>>(18)?,
                        bit_depth: row.get::<_, Option<u32>>(19)?.map(|v| v as u16),
                        bitrate_kbps: row.get::<_, Option<u32>>(20)?,
                        bitrate_kind: row.get(21)?,
                        channels: row.get::<_, Option<u32>>(22)?.map(|v| v as u16),
                        has_artwork: row.get::<_, i32>(23)? != 0,
                        integrated_lufs: row.get(24)?,
                        true_peak_dbtp: row.get(25)?,
                        replay_gain_db: row.get(26)?,
                        legacy_artwork_data_url: None,
                        original_genres,
                        previous_original_genres,
                        source_tags_changed: row.get::<_, i32>(29)? != 0,
                        approved_genre_id: row.get(30)?,
                        swipe_deferred: row.get::<_, i32>(31)? != 0,
                        availability: availability_from_cols(&av_status, av_reason),
                        file_size: row.get::<_, i64>(34)?.max(0) as u64,
                        modified_ms: row.get::<_, Option<i64>>(35)?.map(|v| v.max(0) as u64),
                    })
                })
                .map_err(|e| format!("Failed to read tracks: {e}"))?;
            for t in rows {
                let mut track = t.map_err(|e| format!("Failed to decode track row: {e}"))?;
                track.source_links = links_by_track.remove(&track.id).unwrap_or_default();
                track.playback_reports = reports_by_track.remove(&track.id).unwrap_or_default();
                tracks.push(track);
            }
        }

        let rekordbox: RekordboxSettings = self
            .conn
            .query_row(
                "SELECT value FROM parameters WHERE key = ?1",
                params![PARAM_REKORDBOX],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();

        let loudness: LoudnessSettings = self
            .conn
            .query_row(
                "SELECT value FROM parameters WHERE key = ?1",
                params![PARAM_LOUDNESS],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();

        Ok(LibraryState {
            schema_version: SCHEMA_VERSION,
            roots,
            tracks,
            genres,
            rules,
            pinned_genre_ids,
            rekordbox,
            loudness,
        })
    }

    /// Writes the complete `LibraryState` inside a single SQLite transaction
    /// and verifies imported row counts match. Used for one-time JSON migration.
    pub fn save_full_state(&mut self, state: &LibraryState) -> Result<(), String> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Failed to begin full state transaction: {e}"))?;
        tx.execute_batch(
            "DELETE FROM track_playback_reports;
             DELETE FROM track_source_links;
             DELETE FROM tracks;
             DELETE FROM pinned_genres;
             DELETE FROM rules;
             DELETE FROM genres;
             DELETE FROM roots;",
        )
        .map_err(|e| format!("Failed to clear tables for full save: {e}"))?;

        for root in &state.roots {
            upsert_root(&tx, root)?;
        }
        for genre in &state.genres {
            upsert_genre(&tx, genre)?;
        }
        for rule in &state.rules {
            upsert_rule(&tx, rule)?;
        }
        write_pinned_genres(&tx, &state.pinned_genre_ids)?;
        for track in &state.tracks {
            upsert_track(&tx, track)?;
        }
        write_rekordbox_param(&tx, &state.rekordbox)?;
        write_loudness_param(&tx, &state.loudness)?;

        let track_count: usize = tx
            .query_row("SELECT COUNT(*) FROM tracks", [], |row| {
                row.get::<_, i64>(0).map(|n| n.max(0) as usize)
            })
            .map_err(|e| format!("Failed to verify migrated track count: {e}"))?;
        if track_count != state.tracks.len() {
            return Err(format!(
                "Migration verification failed: expected {} tracks, found {track_count}.",
                state.tracks.len()
            ));
        }
        let genre_count: usize = tx
            .query_row("SELECT COUNT(*) FROM genres", [], |row| {
                row.get::<_, i64>(0).map(|n| n.max(0) as usize)
            })
            .map_err(|e| format!("Failed to verify migrated genre count: {e}"))?;
        if genre_count != state.genres.len() {
            return Err(format!(
                "Migration verification failed: expected {} genres, found {genre_count}.",
                state.genres.len()
            ));
        }

        tx.commit()
            .map_err(|e| format!("Failed to commit full state transaction: {e}"))
    }

    /// Incrementally writes only rows that changed between `before` and `after`
    /// inside a single atomic SQLite transaction.
    pub fn sync_state(
        &mut self,
        before: &LibraryState,
        after: &LibraryState,
    ) -> Result<(), String> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Failed to begin sync transaction: {e}"))?;
        tx.execute_batch("PRAGMA defer_foreign_keys = ON;")
            .map_err(|e| format!("Failed to defer foreign keys: {e}"))?;

        // Roots
        let before_roots: HashMap<&str, &ImportRoot> =
            before.roots.iter().map(|r| (r.id.as_str(), r)).collect();
        let after_root_ids: HashSet<&str> = after.roots.iter().map(|r| r.id.as_str()).collect();
        for old in &before.roots {
            if !after_root_ids.contains(old.id.as_str()) {
                tx.execute("DELETE FROM roots WHERE id = ?1", params![old.id])
                    .map_err(|e| format!("Failed to delete root {}: {e}", old.id))?;
            }
        }
        for root in &after.roots {
            if before_roots.get(root.id.as_str()) != Some(&root) {
                upsert_root(&tx, root)?;
            }
        }

        // Genres (upsert before deletes so reparenting / rules keep valid refs)
        let before_genres: HashMap<&str, &GenreNode> =
            before.genres.iter().map(|g| (g.id.as_str(), g)).collect();
        let after_genre_ids: HashSet<&str> = after.genres.iter().map(|g| g.id.as_str()).collect();
        for genre in &after.genres {
            if before_genres.get(genre.id.as_str()) != Some(&genre) {
                upsert_genre(&tx, genre)?;
            }
        }
        for old in &before.genres {
            if !after_genre_ids.contains(old.id.as_str()) {
                tx.execute("DELETE FROM genres WHERE id = ?1", params![old.id])
                    .map_err(|e| format!("Failed to delete genre {}: {e}", old.id))?;
            }
        }

        // Rules
        let before_rules: HashMap<&str, &GenreRule> =
            before.rules.iter().map(|r| (r.id.as_str(), r)).collect();
        let after_rule_ids: HashSet<&str> = after.rules.iter().map(|r| r.id.as_str()).collect();
        for old in &before.rules {
            if !after_rule_ids.contains(old.id.as_str()) {
                tx.execute("DELETE FROM rules WHERE id = ?1", params![old.id])
                    .map_err(|e| format!("Failed to delete rule {}: {e}", old.id))?;
            }
        }
        for rule in &after.rules {
            if before_rules.get(rule.id.as_str()) != Some(&rule) {
                upsert_rule(&tx, rule)?;
            }
        }

        // Pinned genres
        if before.pinned_genre_ids != after.pinned_genre_ids {
            write_pinned_genres(&tx, &after.pinned_genre_ids)?;
        }

        // Parameters
        if before.rekordbox != after.rekordbox {
            write_rekordbox_param(&tx, &after.rekordbox)?;
        }
        if before.loudness != after.loudness {
            write_loudness_param(&tx, &after.loudness)?;
        }

        // Tracks: delete removed first to avoid UNIQUE(canonical_path) collisions on in-place replacements.
        let before_tracks: HashMap<&str, &TrackRecord> =
            before.tracks.iter().map(|t| (t.id.as_str(), t)).collect();
        let after_track_ids: HashSet<&str> = after.tracks.iter().map(|t| t.id.as_str()).collect();
        for old in &before.tracks {
            if !after_track_ids.contains(old.id.as_str()) {
                tx.execute("DELETE FROM tracks WHERE id = ?1", params![old.id])
                    .map_err(|e| format!("Failed to delete track {}: {e}", old.id))?;
            }
        }
        for track in &after.tracks {
            if before_tracks.get(track.id.as_str()) != Some(&track) {
                upsert_track(&tx, track)?;
            }
        }

        tx.commit()
            .map_err(|e| format!("Failed to commit sync transaction: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn sample_state() -> LibraryState {
        LibraryState {
            schema_version: SCHEMA_VERSION,
            roots: vec![ImportRoot {
                id: "r-1".to_owned(),
                path: "/music".to_owned(),
                added_at_ms: 100,
            }],
            genres: vec![
                GenreNode {
                    id: "g-1".to_owned(),
                    name: "Techno".to_owned(),
                    parent_id: None,
                    sort_order: 0,
                },
                GenreNode {
                    id: "g-2".to_owned(),
                    name: "Hard Groove".to_owned(),
                    parent_id: Some("g-1".to_owned()),
                    sort_order: 0,
                },
            ],
            rules: vec![GenreRule {
                id: "rule-1".to_owned(),
                source_value: "Hardgroove".to_owned(),
                normalized_source: "hardgroove".to_owned(),
                target_genre_id: "g-2".to_owned(),
                kind: RuleKind::Alias,
            }],
            pinned_genre_ids: vec!["g-2".to_owned()],
            rekordbox: RekordboxSettings {
                enabled: true,
                xml_path: Some("/docs/rekordbox.xml".to_owned()),
                export_xml_path: None,
            },
            loudness: LoudnessSettings { target_lufs: -14.0 },
            tracks: vec![TrackRecord {
                id: "t-1".to_owned(),
                canonical_path: "/music/test.aiff".to_owned(),
                root_id: "r-1".to_owned(),
                filename: "test.aiff".to_owned(),
                folder_path: "/music".to_owned(),
                title: Some("Test".to_owned()),
                artist: Some("DJ A".to_owned()),
                mix: None,
                release_album: Some("EP 1".to_owned()),
                label: Some("Label X".to_owned()),
                year: Some(2025),
                bpm: Some(140.0),
                musical_key: Some("7A".to_owned()),
                source_links: vec![SourceLink {
                    id: "sl-1".to_owned(),
                    provider: "SoundCloud".to_owned(),
                    url: "https://soundcloud.com/test/track".to_owned(),
                    kind: SourceLinkKind::ExactRecording,
                    label: Some("Synced".to_owned()),
                }],
                playback_reports: vec![PlaybackReport {
                    player_id: "xdj-700".to_owned(),
                    status: PlaybackReportStatus::PlayedOk,
                    firmware: Some("1.13".to_owned()),
                    date: "2026-12-21".to_owned(),
                    notes: Some("Clean".to_owned()),
                    file_size: 40_000,
                    modified_ms: Some(999),
                }],
                duration_secs: Some(300.5),
                format: "AIFF".to_owned(),
                detected_container: Some("AIFF".to_owned()),
                extension_mismatch: false,
                codec: Some("PCM".to_owned()),
                sample_rate_hz: Some(44_100),
                bit_depth: Some(16),
                bitrate_kbps: Some(1411),
                bitrate_kind: Some("pcm_calculated".to_owned()),
                channels: Some(2),
                has_artwork: true,
                integrated_lufs: Some(-8.5),
                true_peak_dbtp: Some(-0.2),
                replay_gain_db: Some(-0.5),
                legacy_artwork_data_url: None,
                original_genres: vec!["Techno".to_owned()],
                previous_original_genres: Some(vec!["Dance".to_owned()]),
                source_tags_changed: true,
                approved_genre_id: Some("g-2".to_owned()),
                swipe_deferred: false,
                availability: TrackAvailability::Unreadable {
                    reason: "Corrupt".to_owned(),
                },
                file_size: 40_000,
                modified_ms: Some(999),
            }],
        }
    }

    #[test]
    fn round_trips_full_state_and_syncs_incremental_changes() {
        let dir = std::env::temp_dir().join("gordium-sqlite-tests");
        let _ = fs::create_dir_all(&dir);
        let db_path = dir.join(format!("test-{}.db", Uuid::new_v4()));

        let before = sample_state();
        let mut db = SqliteDb::open(&db_path).unwrap();
        db.save_full_state(&before).unwrap();

        let loaded = db.load_state().unwrap();
        assert_eq!(loaded.roots, before.roots);
        assert_eq!(loaded.genres, before.genres);
        assert_eq!(loaded.rules, before.rules);
        assert_eq!(loaded.pinned_genre_ids, before.pinned_genre_ids);
        assert_eq!(loaded.rekordbox, before.rekordbox);
        assert_eq!(loaded.loudness, before.loudness);
        assert_eq!(loaded.tracks, before.tracks);

        // Apply incremental single-track update, parameter change, and track insert.
        let mut after = before.clone();
        after.tracks[0].title = Some("Updated Title".to_owned());
        after.rekordbox.export_xml_path = Some("/docs/out.xml".to_owned());
        after.loudness.target_lufs = -9.0;
        after.pinned_genre_ids = vec!["g-1".to_owned()];
        let mut t2 = before.tracks[0].clone();
        t2.id = "t-2".to_owned();
        t2.canonical_path = "/music/second.aiff".to_owned();
        t2.source_links.clear();
        t2.playback_reports.clear();
        after.tracks.push(t2);

        db.sync_state(&before, &after).unwrap();
        let reloaded = db.load_state().unwrap();
        assert_eq!(reloaded.tracks.len(), 2);
        assert_eq!(reloaded.tracks[0].title.as_deref(), Some("Updated Title"));
        assert_eq!(
            reloaded.rekordbox.export_xml_path.as_deref(),
            Some("/docs/out.xml")
        );
        assert_eq!(reloaded.loudness.target_lufs, -9.0);
        assert_eq!(reloaded.pinned_genre_ids, vec!["g-1".to_owned()]);

        let _ = fs::remove_file(&db_path);
        let _ = fs::remove_file(db_path.with_extension("db-wal"));
        let _ = fs::remove_file(db_path.with_extension("db-shm"));
    }
}
