use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_PINNED_GENRES: usize = 12;
pub const DEFAULT_TARGET_LUFS: f64 = -9.0;

fn default_target_lufs() -> f64 {
    DEFAULT_TARGET_LUFS
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoudnessSettings {
    #[serde(default = "default_target_lufs")]
    pub target_lufs: f64,
}

impl Default for LoudnessSettings {
    fn default() -> Self {
        Self {
            target_lufs: DEFAULT_TARGET_LUFS,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportRoot {
    pub id: String,
    pub path: String,
    pub added_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TrackAvailability {
    Available,
    Offline,
    Unreadable { reason: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceLinkKind {
    Search,
    ExactRecording,
    RelatedVersion,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceLink {
    pub id: String,
    pub provider: String,
    pub url: String,
    pub kind: SourceLinkKind,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackReportStatus {
    NotTested,
    PlayedOk,
    FailedToLoad,
    PlaybackIssue,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackReport {
    pub player_id: String,
    pub status: PlaybackReportStatus,
    pub firmware: Option<String>,
    pub date: String,
    pub notes: Option<String>,
    pub file_size: u64,
    pub modified_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrackRecord {
    pub id: String,
    pub canonical_path: String,
    pub root_id: String,
    pub filename: String,
    pub folder_path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    #[serde(default)]
    pub mix: Option<String>,
    #[serde(default)]
    pub release_album: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub bpm: Option<f32>,
    #[serde(default)]
    pub musical_key: Option<String>,
    #[serde(default)]
    pub source_links: Vec<SourceLink>,
    #[serde(default)]
    pub playback_reports: Vec<PlaybackReport>,
    pub duration_secs: Option<f64>,
    pub format: String,
    #[serde(default)]
    pub detected_container: Option<String>,
    #[serde(default)]
    pub extension_mismatch: bool,
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default)]
    pub sample_rate_hz: Option<u32>,
    #[serde(default)]
    pub bit_depth: Option<u16>,
    #[serde(default)]
    pub bitrate_kbps: Option<u32>,
    #[serde(default)]
    pub bitrate_kind: Option<String>,
    #[serde(default)]
    pub channels: Option<u16>,
    #[serde(default)]
    pub has_artwork: bool,
    #[serde(default)]
    pub integrated_lufs: Option<f64>,
    #[serde(default)]
    pub true_peak_dbtp: Option<f64>,
    #[serde(default)]
    pub replay_gain_db: Option<f64>,
    /// Temporary read-only field for migrating legacy inline base64 covers out of JSON state.
    #[serde(default, rename = "artworkDataUrl", skip_serializing)]
    pub legacy_artwork_data_url: Option<String>,
    pub original_genres: Vec<String>,
    pub previous_original_genres: Option<Vec<String>>,
    pub source_tags_changed: bool,
    pub approved_genre_id: Option<String>,
    pub swipe_deferred: bool,
    pub availability: TrackAvailability,
    pub file_size: u64,
    pub modified_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GenreNode {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    Alias,
    BroadMapping,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GenreRule {
    pub id: String,
    pub source_value: String,
    pub normalized_source: String,
    pub target_genre_id: String,
    pub kind: RuleKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RekordboxSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub xml_path: Option<String>,
    #[serde(default)]
    pub export_xml_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryState {
    pub schema_version: u32,
    pub roots: Vec<ImportRoot>,
    pub tracks: Vec<TrackRecord>,
    pub genres: Vec<GenreNode>,
    pub rules: Vec<GenreRule>,
    pub pinned_genre_ids: Vec<String>,
    #[serde(default)]
    pub rekordbox: RekordboxSettings,
    #[serde(default)]
    pub loudness: LoudnessSettings,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            roots: Vec::new(),
            tracks: Vec::new(),
            genres: Vec::new(),
            rules: Vec::new(),
            pinned_genre_ids: Vec::new(),
            rekordbox: RekordboxSettings::default(),
            loudness: LoudnessSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MatchVia {
    ExactTag,
    Alias,
    BroadMapping,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EffectiveResolution {
    Approved {
        #[serde(rename = "genreId")]
        genre_id: String,
    },
    Matched {
        #[serde(rename = "genreId")]
        genre_id: String,
        via: MatchVia,
    },
    Missing,
    Unrecognized {
        #[serde(rename = "rawValues")]
        raw_values: Vec<String>,
        #[serde(rename = "unrecognizedValues")]
        unrecognized_values: Vec<String>,
        #[serde(rename = "suggestedParentIds")]
        suggested_parent_ids: Vec<String>,
    },
    Conflict {
        #[serde(rename = "rawValues")]
        raw_values: Vec<String>,
        #[serde(rename = "candidateGenreIds")]
        candidate_genre_ids: Vec<String>,
        reason: String,
    },
    LockedFormat {
        #[serde(rename = "rawValues")]
        raw_values: Vec<String>,
        reason: String,
    },
}

impl EffectiveResolution {
    pub fn resolved_genre_id(&self) -> Option<&str> {
        match self {
            Self::Approved { genre_id } | Self::Matched { genre_id, .. } => Some(genre_id.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedTrackView {
    pub id: String,
    pub canonical_path: String,
    pub root_id: String,
    pub filename: String,
    pub folder_path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub mix: Option<String>,
    pub release_album: Option<String>,
    pub label: Option<String>,
    pub year: Option<u32>,
    pub bpm: Option<f32>,
    pub musical_key: Option<String>,
    pub source_links: Vec<SourceLink>,
    pub playback_reports: Vec<PlaybackReport>,
    pub duration_secs: Option<f64>,
    pub format: String,
    pub detected_container: Option<String>,
    pub extension_mismatch: bool,
    pub codec: Option<String>,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u16>,
    pub bitrate_kbps: Option<u32>,
    pub bitrate_kind: Option<String>,
    pub channels: Option<u16>,
    pub has_artwork: bool,
    pub integrated_lufs: Option<f64>,
    pub true_peak_dbtp: Option<f64>,
    pub replay_gain_db: Option<f64>,
    #[serde(default)]
    pub modified_ms: Option<u64>,
    pub original_genres: Vec<String>,
    pub previous_original_genres: Option<Vec<String>>,
    pub source_tags_changed: bool,
    pub approved_genre_id: Option<String>,
    pub swipe_deferred: bool,
    pub availability: TrackAvailability,
    pub file_size: u64,
    pub id3_locked: bool,
    pub resolution: EffectiveResolution,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenreView {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub sort_order: i32,
    pub full_path: String,
    pub has_name_collision: bool,
    pub direct_count: usize,
    pub inclusive_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewGroupView {
    pub key: String,
    pub display_value: String,
    pub raw_variants: Vec<String>,
    pub track_ids: Vec<String>,
    pub count: usize,
    pub kind: String,
    pub suggested_parent_ids: Vec<String>,
    pub candidate_genre_ids: Vec<String>,
    pub conflict_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateMatchKind {
    ExactFile,
    SameTrack,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroupView {
    pub id: String,
    pub kind: DuplicateMatchKind,
    pub label: String,
    pub reason: String,
    pub track_ids: Vec<String>,
    pub recommended_keep_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceCounts {
    pub total: usize,
    pub assigned: usize,
    pub missing_fresh: usize,
    pub missing_later: usize,
    pub unrecognized: usize,
    pub conflict: usize,
    pub locked_format: usize,
    pub unavailable: usize,
    pub offline: usize,
    pub unreadable: usize,
    pub duplicates: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSnapshot {
    pub roots: Vec<ImportRoot>,
    pub tracks: Vec<ResolvedTrackView>,
    pub genres: Vec<GenreView>,
    pub rules: Vec<GenreRule>,
    pub review_groups: Vec<ReviewGroupView>,
    pub duplicate_groups: Vec<DuplicateGroupView>,
    pub pinned_genre_ids: Vec<String>,
    pub rekordbox: RekordboxSettings,
    pub loudness: LoudnessSettings,
    pub counts: WorkspaceCounts,
    pub undo_label: Option<String>,
    pub undo_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub root: ImportRoot,
    pub added: usize,
    pub updated: usize,
    pub duplicates_skipped: usize,
    pub unreadable: usize,
    pub duplicate_groups: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RescanSummary {
    pub updated: usize,
    pub newly_added: usize,
    pub marked_offline: usize,
    pub tags_changed: usize,
    pub unreadable: usize,
    pub duplicate_groups: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpactPreview {
    pub title: String,
    pub affected_track_count: usize,
    pub affected_track_names: Vec<String>,
    pub affected_child_count: usize,
    pub affected_rule_count: usize,
    pub affected_pin_count: usize,
    pub newly_matched_track_count: usize,
    pub conflict_warnings: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ResolutionAction {
    AddGenre {
        name: String,
        #[serde(rename = "parentId")]
        parent_id: Option<String>,
    },
    AssignExisting {
        #[serde(rename = "genreId")]
        genre_id: String,
        #[serde(rename = "rememberRule")]
        remember_rule: Option<RuleKind>,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionRequest {
    pub group_key: String,
    pub track_ids: Vec<String>,
    pub decision: ResolutionAction,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveformData {
    pub duration_secs: f64,
    pub peaks: Vec<f32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoResult {
    pub undone_label: String,
    pub preserved_genre_names: Vec<String>,
    pub snapshot: WorkspaceSnapshot,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedMetadataSuggestion {
    pub artist: Option<String>,
    pub title: Option<String>,
    pub mix: Option<String>,
    pub cleaned_items: Vec<String>,
    pub search_query: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrackMetadataUpdate {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub mix: Option<String>,
    pub release_album: Option<String>,
    pub label: Option<String>,
    pub year: Option<u32>,
    pub bpm: Option<f32>,
    pub musical_key: Option<String>,
}
