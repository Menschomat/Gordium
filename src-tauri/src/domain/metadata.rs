use super::model::{ParsedMetadataSuggestion, SourceLink, SourceLinkKind};
use uuid::Uuid;

const PROMO_MARKERS: &[&str] = &[
    "[premiere]",
    "(premiere)",
    "[free download]",
    "(free download)",
    "[free dl]",
    "(free dl)",
    "[promo]",
    "(promo)",
    "[unreleased]",
    "(unreleased)",
    "[master]",
    "(master)",
    "[final]",
    "(final)",
    "[wav]",
    "(wav)",
    "[aiff]",
    "(aiff)",
    "[mp3]",
    "(mp3)",
    "[flac]",
    "(flac)",
    "[320]",
    "(320)",
];

const MIX_KEYWORDS: &[&str] = &[
    "mix",
    "remix",
    "edit",
    "bootleg",
    "flip",
    "rework",
    "dub",
    "vip",
    "version",
    "extended",
    "radio",
    "original",
    "club",
    "instrumental",
    "acapella",
];

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Validates that a user-entered source URL uses http:// or https:// only.
pub fn validate_source_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL cannot be blank.".to_owned());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return Err("Only http:// or https:// web links are allowed.".to_owned());
    }
    if trimmed.contains(char::is_whitespace) {
        return Err("URL must not contain spaces.".to_owned());
    }
    Ok(trimmed.to_owned())
}

pub fn build_source_link(
    provider: &str,
    url: &str,
    kind: SourceLinkKind,
    label: Option<String>,
) -> Result<SourceLink, String> {
    let valid_url = validate_source_url(url)?;
    let clean_provider = collapse_whitespace(provider);
    if clean_provider.is_empty() {
        return Err("Provider name cannot be blank.".to_owned());
    }
    let clean_label = label
        .map(|s| collapse_whitespace(&s))
        .filter(|s| !s.is_empty());

    Ok(SourceLink {
        id: Uuid::new_v4().to_string(),
        provider: clean_provider,
        url: valid_url,
        kind,
        label: clean_label,
    })
}

/// Parses artist, title, and mix/version from a track filename as editable suggestions.
/// Removes promotional noise (e.g. `[PREMIERE]`, `[FREE DL]`, underscores) while preserving
/// remix credits, featured artists, bootlegs, and version labels.
pub fn suggest_metadata_from_filename(
    filename: &str,
    existing_artist: Option<&str>,
    existing_title: Option<&str>,
) -> ParsedMetadataSuggestion {
    let stem = filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(filename);

    let mut working = stem.replace('_', " ");
    let mut cleaned_items = Vec::new();

    // Strip known promotional markers case-insensitively.
    for marker in PROMO_MARKERS {
        let lower = working.to_ascii_lowercase();
        if let Some(pos) = lower.find(marker) {
            let matched = working[pos..pos + marker.len()].to_owned();
            working.replace_range(pos..pos + marker.len(), " ");
            cleaned_items.push(format!("Removed promo marker {matched}"));
        }
    }

    // Strip leading numeric track index like "01 - " or "01. ".
    let trimmed = working.trim();
    let stripped_leading = if let Some(rest) = trimmed
        .split_once(" - ")
        .filter(|(prefix, _)| !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()))
        .map(|(_, r)| r)
    {
        cleaned_items.push("Removed leading track number".to_owned());
        rest.to_owned()
    } else if let Some(rest) = trimmed
        .split_once(". ")
        .filter(|(prefix, _)| !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()))
        .map(|(_, r)| r)
    {
        cleaned_items.push("Removed leading track number".to_owned());
        rest.to_owned()
    } else {
        trimmed.to_owned()
    };

    working = collapse_whitespace(&stripped_leading);

    let (parsed_artist, mut parsed_title) = if let Some((a, t)) = working.split_once(" - ") {
        let a_clean = collapse_whitespace(a);
        let t_clean = collapse_whitespace(t);
        if !a_clean.is_empty() && !t_clean.is_empty() {
            (Some(a_clean), Some(t_clean))
        } else {
            (None, Some(working.clone()))
        }
    } else {
        (None, Some(working.clone()).filter(|s| !s.is_empty()))
    };

    // Extract trailing parenthetical/bracketed mix/version if it contains a mix keyword.
    let mut parsed_mix = None;
    if let Some(ref title_val) = parsed_title
        && title_val.ends_with(')')
        && let Some(open_idx) = title_val.rfind('(')
    {
        let inner = title_val[open_idx + 1..title_val.len() - 1].trim();
        let inner_lower = inner.to_ascii_lowercase();
        if !inner.is_empty() && MIX_KEYWORDS.iter().any(|kw| inner_lower.contains(kw)) {
            parsed_mix = Some(inner.to_owned());
            let base = collapse_whitespace(&title_val[..open_idx]);
            if !base.is_empty() {
                parsed_title = Some(base);
            }
        }
    }

    let query_artist = existing_artist
        .map(collapse_whitespace)
        .filter(|s| !s.is_empty())
        .or_else(|| parsed_artist.clone());
    let query_title = existing_title
        .map(collapse_whitespace)
        .filter(|s| !s.is_empty())
        .or_else(|| parsed_title.clone());
    let mut query_parts = Vec::new();
    if let Some(a) = query_artist {
        query_parts.push(a);
    }
    if let Some(t) = query_title {
        query_parts.push(t);
    }
    if let Some(ref m) = parsed_mix {
        query_parts.push(m.clone());
    }
    let search_query = query_parts.join(" ");

    ParsedMetadataSuggestion {
        artist: parsed_artist,
        title: parsed_title,
        mix: parsed_mix,
        cleaned_items,
        search_query,
    }
}
