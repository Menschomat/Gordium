use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::metadata::suggest_metadata_from_filename;
use super::model::TrackRecord;
use super::progress::ProgressReporter;

const USER_AGENT: &str = "Gordium/0.1.0 (desktop DJ library tool)";
const MIN_REQUEST_INTERVAL: Duration = Duration::from_millis(1100);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MB_BASE_URL: &str = "https://musicbrainz.org/ws/2/recording/";

static LAST_REQUEST: Mutex<Option<Instant>> = Mutex::new(None);
static MB_AGENT: OnceLock<ureq::Agent> = OnceLock::new();

fn mb_agent() -> &'static ureq::Agent {
    MB_AGENT.get_or_init(|| {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(REQUEST_TIMEOUT))
            .build();
        ureq::Agent::new_with_config(config)
    })
}

const MIX_WORDS: &[&str] = &[
    "extended",
    "radio",
    "remix",
    "edit",
    "vip",
    "dub",
    "bootleg",
    "flip",
    "rework",
    "club",
    "instrumental",
    "acapella",
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConfidenceTier {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicBrainzCandidate {
    pub mbid: String,
    pub url: String,
    pub title: String,
    pub artist: String,
    pub release_album: Option<String>,
    pub year: Option<u32>,
    pub duration_secs: Option<f64>,
    pub mb_score: u32,
    pub confidence_score: u32,
    pub confidence: ConfidenceTier,
    pub reasons: Vec<String>,
    pub warnings: Vec<String>,
    pub genre_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchLookupItem {
    pub track_id: String,
    pub filename: String,
    pub query: String,
    pub candidates: Vec<MusicBrainzCandidate>,
    pub error: Option<String>,
    pub canceled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchLookupReport {
    pub total_requested: usize,
    pub processed: usize,
    pub high_count: usize,
    pub medium_count: usize,
    pub low_count: usize,
    pub no_match_count: usize,
    pub error_count: usize,
    pub was_canceled: bool,
    pub items: Vec<BatchLookupItem>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchApplyCandidate {
    pub track_id: String,
    pub mbid: String,
    pub title: String,
    pub artist: String,
    pub release_album: Option<String>,
    pub year: Option<u32>,
    pub url: String,
    pub fill_blanks_only: bool,
}

#[derive(Debug, Deserialize)]
struct MbSearchResponse {
    #[serde(default)]
    recordings: Vec<MbRecording>,
}

#[derive(Debug, Deserialize)]
struct MbRecording {
    id: String,
    title: String,
    #[serde(default)]
    score: u32,
    length: Option<u64>,
    #[serde(default, rename = "artist-credit")]
    artist_credit: Vec<MbArtistCredit>,
    #[serde(default)]
    releases: Vec<MbRelease>,
    #[serde(default)]
    tags: Vec<MbTag>,
}

#[derive(Debug, Deserialize)]
struct MbArtistCredit {
    name: Option<String>,
    #[serde(default)]
    joinphrase: Option<String>,
    artist: Option<MbArtistRef>,
}

#[derive(Debug, Deserialize)]
struct MbArtistRef {
    name: String,
}

#[derive(Debug, Deserialize)]
struct MbRelease {
    title: String,
    date: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MbTag {
    name: String,
    #[serde(default)]
    count: i32,
}

fn normalize_tokens(input: &str) -> HashSet<String> {
    input
        .to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .map(ToOwned::to_owned)
        .collect()
}

fn extract_mix_keywords(input: &str) -> HashSet<&'static str> {
    let lower = input.to_ascii_lowercase();
    MIX_WORDS
        .iter()
        .copied()
        .filter(|kw| {
            lower
                .split(|c: char| !c.is_alphanumeric())
                .any(|t| t == *kw)
        })
        .collect()
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    if union == 0.0 { 0.0 } else { inter / union }
}

fn format_artist_credit(credits: &[MbArtistCredit]) -> String {
    let mut out = String::new();
    for credit in credits {
        if let Some(name) = credit
            .name
            .as_deref()
            .or_else(|| credit.artist.as_ref().map(|a| a.name.as_str()))
        {
            out.push_str(name);
        }
        if let Some(jp) = credit.joinphrase.as_deref() {
            out.push_str(jp);
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        "Unknown artist".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn parse_year(date: Option<&str>) -> Option<u32> {
    let s = date?.trim();
    if s.len() >= 4 {
        s[..4]
            .parse::<u32>()
            .ok()
            .filter(|&y| (1900..=2100).contains(&y))
    } else {
        None
    }
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            other => {
                out.push('%');
                out.push_str(&format!("{other:02X}"));
            }
        }
    }
    out
}

fn respect_rate_limit() {
    let wait = {
        let mut last = match LAST_REQUEST.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        let now = Instant::now();
        let delay = last
            .and_then(|prev| MIN_REQUEST_INTERVAL.checked_sub(now.duration_since(prev)))
            .unwrap_or(Duration::ZERO);
        *last = Some(now + delay);
        delay
    };
    if !wait.is_zero() {
        thread::sleep(wait);
    }
}

pub fn parse_musicbrainz_response(
    json_body: &str,
    local_artist: Option<&str>,
    local_title: Option<&str>,
    local_mix: Option<&str>,
    local_duration_secs: Option<f64>,
) -> Result<Vec<MusicBrainzCandidate>, String> {
    let parsed: MbSearchResponse =
        serde_json::from_str(json_body).map_err(|e| format!("Invalid MusicBrainz JSON: {e}"))?;

    let local_title_tokens = local_title.map(normalize_tokens).unwrap_or_default();
    let local_artist_tokens = local_artist.map(normalize_tokens).unwrap_or_default();
    let local_mix_text = format!(
        "{} {}",
        local_title.unwrap_or_default(),
        local_mix.unwrap_or_default()
    );
    let local_mix_kw = extract_mix_keywords(&local_mix_text);

    let mut candidates: Vec<MusicBrainzCandidate> = parsed
        .recordings
        .into_iter()
        .map(|rec| {
            let artist = format_artist_credit(&rec.artist_credit);
            let duration_secs = rec.length.map(|ms| ms as f64 / 1000.0);
            let first_release = rec.releases.first();
            let release_album = first_release.map(|r| r.title.clone());
            let year = first_release.and_then(|r| parse_year(r.date.as_deref()));

            let mut genre_tags: Vec<MbTag> = rec
                .tags
                .into_iter()
                .filter(|t| !t.name.trim().is_empty())
                .collect();
            genre_tags.sort_by_key(|a| std::cmp::Reverse(a.count));
            let top_tags: Vec<String> = genre_tags
                .into_iter()
                .take(3)
                .map(|t| t.name.trim().to_owned())
                .collect();

            let mut reasons = Vec::new();
            let mut warnings = Vec::new();
            let mut score = (rec.score as f64) * 0.45;
            let mut hard_duration_mismatch = false;
            let mut mix_mismatch = false;

            // Title similarity
            let cand_title_tokens = normalize_tokens(&rec.title);
            if !local_title_tokens.is_empty() {
                let sim = jaccard(&local_title_tokens, &cand_title_tokens);
                if sim >= 0.99 {
                    score += 22.0;
                    reasons.push("Title exact match".to_owned());
                } else if sim >= 0.5 {
                    score += 12.0;
                    reasons.push("Title partial match".to_owned());
                } else {
                    warnings.push("Title differs".to_owned());
                }
            }

            // Artist similarity
            let cand_artist_tokens = normalize_tokens(&artist);
            if !local_artist_tokens.is_empty() {
                let sim = jaccard(&local_artist_tokens, &cand_artist_tokens);
                if sim >= 0.99 {
                    score += 18.0;
                    reasons.push("Artist exact match".to_owned());
                } else if sim >= 0.5 {
                    score += 9.0;
                    reasons.push("Artist partial match".to_owned());
                } else {
                    warnings.push("Artist differs".to_owned());
                }
            }

            // Mix / version check
            let cand_mix_kw = extract_mix_keywords(&rec.title);
            if !local_mix_kw.is_empty() || !cand_mix_kw.is_empty() {
                if local_mix_kw == cand_mix_kw {
                    score += 8.0;
                    reasons.push("Mix/version matches".to_owned());
                } else {
                    mix_mismatch = true;
                    score -= 18.0;
                    warnings.push("Mix/version mismatch".to_owned());
                }
            }

            // Duration check (unknown duration is NEVER treated as a match)
            match (local_duration_secs, duration_secs) {
                (Some(loc), Some(cand)) if loc > 0.0 && cand > 0.0 => {
                    let delta = (loc - cand).abs();
                    if delta <= 3.0 {
                        score += 20.0;
                        reasons.push(format!("Duration ±{delta:.1}s"));
                    } else if delta <= 15.0 {
                        score += 6.0;
                        reasons.push(format!("Duration close (±{delta:.0}s)"));
                    } else {
                        hard_duration_mismatch = true;
                        score -= 30.0;
                        warnings.push(format!("Duration mismatch (±{delta:.0}s)"));
                    }
                }
                _ => {
                    warnings.push("Duration unknown (not verified)".to_owned());
                }
            }

            let clamped = score.round().clamp(0.0, 100.0) as u32;
            let confidence = if clamped >= 78 && !hard_duration_mismatch && !mix_mismatch {
                ConfidenceTier::High
            } else if clamped >= 50 && !hard_duration_mismatch {
                ConfidenceTier::Medium
            } else {
                ConfidenceTier::Low
            };

            let url = format!("https://musicbrainz.org/recording/{}", rec.id);
            MusicBrainzCandidate {
                mbid: rec.id,
                url,
                title: rec.title,
                artist,
                release_album,
                year,
                duration_secs,
                mb_score: rec.score,
                confidence_score: clamped,
                confidence,
                reasons,
                warnings,
                genre_tags: top_tags,
            }
        })
        .collect();

    candidates.sort_by_key(|a| std::cmp::Reverse(a.confidence_score));
    Ok(candidates)
}

pub fn lookup_musicbrainz(
    query: &str,
    local_artist: Option<&str>,
    local_title: Option<&str>,
    local_mix: Option<&str>,
    local_duration_secs: Option<f64>,
) -> Result<Vec<MusicBrainzCandidate>, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err("Enter a search query before looking up on MusicBrainz.".to_owned());
    }

    respect_rate_limit();

    let url = format!(
        "{MB_BASE_URL}?query={}&fmt=json&limit=8",
        percent_encode(trimmed)
    );
    let mut response = mb_agent()
        .get(&url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json")
        .call()
        .map_err(|e| format!("MusicBrainz request failed (offline or rate-limited): {e}"))?;

    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Failed to read MusicBrainz response: {e}"))?;

    parse_musicbrainz_response(
        &body,
        local_artist,
        local_title,
        local_mix,
        local_duration_secs,
    )
}

pub fn lookup_musicbrainz_batch_with_progress(
    tracks: &[TrackRecord],
    cancel_flag: &AtomicBool,
    progress: &ProgressReporter,
) -> BatchLookupReport {
    cancel_flag.store(false, Ordering::Relaxed);
    let total_requested = tracks.len();
    progress.start(
        Some(total_requested),
        Some("Starting MusicBrainz lookup…".to_owned()),
    );
    let mut items = Vec::with_capacity(total_requested);
    let mut processed = 0usize;
    let mut high_count = 0usize;
    let mut medium_count = 0usize;
    let mut low_count = 0usize;
    let mut no_match_count = 0usize;
    let mut error_count = 0usize;
    let mut was_canceled = false;

    for (idx, track) in tracks.iter().enumerate() {
        progress.advance(idx, Some(total_requested), Some(track.filename.clone()));
        if cancel_flag.load(Ordering::Relaxed) {
            was_canceled = true;
            items.push(BatchLookupItem {
                track_id: track.id.clone(),
                filename: track.filename.clone(),
                query: String::new(),
                candidates: Vec::new(),
                error: None,
                canceled: true,
            });
            continue;
        }

        let suggestion = suggest_metadata_from_filename(
            &track.filename,
            track.artist.as_deref(),
            track.title.as_deref(),
        );
        let query = suggestion.search_query;
        let effective_artist = track.artist.as_deref().or(suggestion.artist.as_deref());
        let effective_title = track.title.as_deref().or(suggestion.title.as_deref());
        let effective_mix = track.mix.as_deref().or(suggestion.mix.as_deref());

        processed += 1;
        match lookup_musicbrainz(
            &query,
            effective_artist,
            effective_title,
            effective_mix,
            track.duration_secs,
        ) {
            Ok(candidates) => {
                match candidates.first().map(|c| c.confidence) {
                    Some(ConfidenceTier::High) => high_count += 1,
                    Some(ConfidenceTier::Medium) => medium_count += 1,
                    Some(ConfidenceTier::Low) => low_count += 1,
                    None => no_match_count += 1,
                }
                items.push(BatchLookupItem {
                    track_id: track.id.clone(),
                    filename: track.filename.clone(),
                    query,
                    candidates,
                    error: None,
                    canceled: false,
                });
            }
            Err(err) => {
                error_count += 1;
                items.push(BatchLookupItem {
                    track_id: track.id.clone(),
                    filename: track.filename.clone(),
                    query,
                    candidates: Vec::new(),
                    error: Some(err),
                    canceled: false,
                });
            }
        }
    }

    progress.advance(total_requested, Some(total_requested), None);
    progress.finish();
    BatchLookupReport {
        total_requested,
        processed,
        high_count,
        medium_count,
        low_count,
        no_match_count,
        error_count,
        was_canceled,
        items,
    }
}
