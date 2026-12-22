use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::audio::is_id3_standard_format;
use super::model::{
    EffectiveResolution, GenreNode, GenreRule, GenreView, MatchVia, ResolvedTrackView,
    ReviewGroupView, RuleKind, TrackAvailability, TrackRecord, WorkspaceCounts,
};

/// Normalize case and redundant whitespace only for matching; never alters stored original text.
pub fn normalize_label(input: &str) -> String {
    input
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn clean_display_name(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn word_tokens(input: &str) -> HashSet<String> {
    normalize_label(input)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|tok| tok.len() >= 3)
        .map(ToOwned::to_owned)
        .collect()
}

fn suggest_parent_ids(raw_values: &[String], genres: &[GenreNode]) -> Vec<String> {
    let mut input_tokens = HashSet::new();
    for raw in raw_values {
        input_tokens.extend(word_tokens(raw));
    }
    if input_tokens.is_empty() {
        return Vec::new();
    }

    let mut matches: Vec<(usize, String)> = Vec::new();
    for genre in genres {
        let genre_tokens = word_tokens(&genre.name);
        let overlap = genre_tokens.intersection(&input_tokens).count();
        if overlap > 0 {
            matches.push((overlap, genre.id.clone()));
        }
    }
    matches.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    matches.into_iter().map(|(_, id)| id).take(5).collect()
}

struct ResolutionIndex<'a> {
    genres: &'a [GenreNode],
    genre_ids: HashSet<&'a str>,
    canonical_by_norm: HashMap<String, Vec<&'a GenreNode>>,
    rules_by_norm: HashMap<String, Vec<&'a GenreRule>>,
    children_by_parent: HashMap<Option<&'a str>, Vec<&'a str>>,
}

impl<'a> ResolutionIndex<'a> {
    fn new(genres: &'a [GenreNode], rules: &'a [GenreRule]) -> Self {
        let genre_ids: HashSet<&'a str> = genres.iter().map(|g| g.id.as_str()).collect();
        let mut canonical_by_norm: HashMap<String, Vec<&'a GenreNode>> = HashMap::new();
        let mut children_by_parent: HashMap<Option<&'a str>, Vec<&'a str>> = HashMap::new();
        for genre in genres {
            canonical_by_norm
                .entry(normalize_label(&genre.name))
                .or_default()
                .push(genre);
            let parent = genre
                .parent_id
                .as_deref()
                .filter(|pid| genre_ids.contains(pid));
            children_by_parent
                .entry(parent)
                .or_default()
                .push(genre.id.as_str());
        }
        let mut rules_by_norm: HashMap<String, Vec<&'a GenreRule>> = HashMap::new();
        for rule in rules {
            if genre_ids.contains(rule.target_genre_id.as_str()) {
                rules_by_norm
                    .entry(rule.normalized_source.clone())
                    .or_default()
                    .push(rule);
            }
        }
        Self {
            genres,
            genre_ids,
            canonical_by_norm,
            rules_by_norm,
            children_by_parent,
        }
    }

    fn inclusive_count(&self, root_id: &str, direct_counts: &HashMap<String, usize>) -> usize {
        let mut total = 0usize;
        let mut visited: HashSet<&str> = HashSet::new();
        let mut stack = vec![root_id];
        while let Some(cur) = stack.pop() {
            if !visited.insert(cur) {
                continue;
            }
            total += direct_counts.get(cur).copied().unwrap_or(0);
            if let Some(children) = self.children_by_parent.get(&Some(cur)) {
                stack.extend(children.iter().copied());
            }
        }
        total
    }
}

pub fn resolve_track(
    track: &TrackRecord,
    genres: &[GenreNode],
    rules: &[GenreRule],
) -> EffectiveResolution {
    let index = ResolutionIndex::new(genres, rules);
    resolve_track_with_index(track, &index)
}

fn resolve_track_with_index(
    track: &TrackRecord,
    index: &ResolutionIndex<'_>,
) -> EffectiveResolution {
    // 0. Non-ID3-standard formats (e.g. WAV) are locked out of genre matching/assignment
    // until converted to a standard format (default AIFF). Non-standard embedded tags are
    // preserved read-only in `raw_values`.
    if !is_id3_standard_format(&track.format) {
        let raw_values: Vec<String> = track
            .original_genres
            .iter()
            .map(|s| clean_display_name(s))
            .filter(|s| !s.is_empty())
            .collect();
        return EffectiveResolution::LockedFormat {
            raw_values,
            reason: format!(
                "{} does not support standard ID3 tags. Convert to AIFF to unlock genre tagging.",
                track.format
            ),
        };
    }

    // 1. Approved per-track choice always wins.
    if let Some(approved_id) = track.approved_genre_id.as_deref()
        && index.genre_ids.contains(approved_id)
    {
        return EffectiveResolution::Approved {
            genre_id: approved_id.to_owned(),
        };
    }

    // Filter out blank/whitespace-only entries while preserving original strings when reporting.
    let non_empty_raw: Vec<String> = track
        .original_genres
        .iter()
        .map(|s| clean_display_name(s))
        .filter(|s| !s.is_empty())
        .collect();

    // 2. Empty tags enter Missing (Fresh or Later depending on swipe_deferred).
    if non_empty_raw.is_empty() {
        return EffectiveResolution::Missing;
    }

    let canonical_by_norm = &index.canonical_by_norm;
    let rules_by_norm = &index.rules_by_norm;

    let mut matched_targets: BTreeMap<String, MatchVia> = BTreeMap::new();
    let mut unrecognized: Vec<String> = Vec::new();
    let mut conflict_reasons: Vec<String> = Vec::new();
    let mut conflict_candidates: BTreeSet<String> = BTreeSet::new();

    for raw in &non_empty_raw {
        let norm = normalize_label(raw);
        let canonical_matches = canonical_by_norm.get(&norm);
        let rule_matches = rules_by_norm.get(&norm);

        let mut local_targets: BTreeSet<String> = BTreeSet::new();

        if let Some(nodes) = canonical_matches {
            for node in nodes {
                local_targets.insert(node.id.clone());
                matched_targets
                    .entry(node.id.clone())
                    .or_insert(MatchVia::ExactTag);
            }
        }

        if let Some(matched_rules) = rule_matches {
            for rule in matched_rules {
                local_targets.insert(rule.target_genre_id.clone());
                let via = match rule.kind {
                    RuleKind::Alias => MatchVia::Alias,
                    RuleKind::BroadMapping => MatchVia::BroadMapping,
                };
                matched_targets
                    .entry(rule.target_genre_id.clone())
                    .and_modify(|existing| {
                        if *existing != MatchVia::ExactTag && via == MatchVia::Alias {
                            *existing = via;
                        }
                    })
                    .or_insert(via);
            }
        }

        if canonical_matches.is_some() && rule_matches.is_some() && local_targets.len() > 1 {
            conflict_reasons.push(format!(
                "\"{raw}\" matches both an existing genre and a saved mapping rule"
            ));
            conflict_candidates.extend(local_targets);
        } else if canonical_matches.is_some_and(|nodes| nodes.len() > 1) {
            conflict_reasons.push(format!(
                "\"{raw}\" matches multiple genres with the same name"
            ));
            conflict_candidates.extend(local_targets);
        } else if rule_matches.is_some_and(|rs| rs.len() > 1) && local_targets.len() > 1 {
            conflict_reasons.push(format!("\"{raw}\" matches conflicting mapping rules"));
            conflict_candidates.extend(local_targets);
        } else if local_targets.is_empty() {
            unrecognized.push(raw.clone());
        }
    }

    if !conflict_reasons.is_empty() {
        conflict_candidates.extend(matched_targets.keys().cloned());
        return EffectiveResolution::Conflict {
            raw_values: non_empty_raw,
            candidate_genre_ids: conflict_candidates.into_iter().collect(),
            reason: conflict_reasons.join("; "),
        };
    }

    if matched_targets.len() > 1 {
        return EffectiveResolution::Conflict {
            raw_values: non_empty_raw,
            candidate_genre_ids: matched_targets.into_keys().collect(),
            reason: "Multiple distinct genres present in source tags".to_owned(),
        };
    }

    if !unrecognized.is_empty() {
        let suggested = suggest_parent_ids(&unrecognized, index.genres);
        return EffectiveResolution::Unrecognized {
            raw_values: non_empty_raw,
            unrecognized_values: unrecognized,
            suggested_parent_ids: suggested,
        };
    }

    if let Some((genre_id, via)) = matched_targets.into_iter().next() {
        return EffectiveResolution::Matched { genre_id, via };
    }

    EffectiveResolution::Missing
}

pub fn build_genre_paths(genres: &[GenreNode]) -> (HashMap<String, String>, HashSet<String>) {
    let by_id: HashMap<&str, &GenreNode> = genres.iter().map(|g| (g.id.as_str(), g)).collect();
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for g in genres {
        *name_counts.entry(normalize_label(&g.name)).or_insert(0) += 1;
    }

    let mut collisions = HashSet::new();
    for g in genres {
        if name_counts
            .get(&normalize_label(&g.name))
            .copied()
            .unwrap_or(0)
            > 1
        {
            collisions.insert(g.id.clone());
        }
    }

    let mut paths = HashMap::new();
    for genre in genres {
        let mut segments = vec![genre.name.clone()];
        let mut visited = HashSet::new();
        visited.insert(genre.id.as_str());
        let mut cursor = genre.parent_id.as_deref();
        while let Some(pid) = cursor {
            if !visited.insert(pid) {
                break;
            }
            if let Some(parent) = by_id.get(pid) {
                segments.push(parent.name.clone());
                cursor = parent.parent_id.as_deref();
            } else {
                break;
            }
        }
        segments.reverse();
        paths.insert(genre.id.clone(), segments.join(" / "));
    }

    (paths, collisions)
}

pub fn collect_descendant_ids(root_id: &str, genres: &[GenreNode]) -> HashSet<String> {
    let mut result = HashSet::new();
    let mut stack = vec![root_id.to_owned()];
    while let Some(current) = stack.pop() {
        if !result.insert(current.clone()) {
            continue;
        }
        for node in genres {
            if node.parent_id.as_deref() == Some(current.as_str()) {
                stack.push(node.id.clone());
            }
        }
    }
    result
}

pub fn compute_workspace_views(
    tracks: &[TrackRecord],
    genres: &[GenreNode],
    rules: &[GenreRule],
) -> (
    Vec<ResolvedTrackView>,
    Vec<GenreView>,
    Vec<ReviewGroupView>,
    WorkspaceCounts,
) {
    let mut resolved_tracks = Vec::with_capacity(tracks.len());
    let mut direct_counts: HashMap<String, usize> = HashMap::new();
    let mut assigned_count = 0usize;
    let mut missing_fresh = 0usize;
    let mut missing_later = 0usize;
    let mut unrecognized_count = 0usize;
    let mut conflict_count = 0usize;
    let mut locked_format_count = 0usize;
    let mut offline_count = 0usize;
    let mut unreadable_count = 0usize;

    struct GroupBuilder {
        display_value: String,
        raw_variants: BTreeSet<String>,
        track_ids: Vec<String>,
        kind: String,
        suggested_parent_ids: BTreeSet<String>,
        candidate_genre_ids: BTreeSet<String>,
        conflict_reason: Option<String>,
    }

    let mut groups: BTreeMap<String, GroupBuilder> = BTreeMap::new();
    let index = ResolutionIndex::new(genres, rules);

    for track in tracks {
        match track.availability {
            TrackAvailability::Offline => offline_count += 1,
            TrackAvailability::Unreadable { .. } => unreadable_count += 1,
            TrackAvailability::Available => {}
        }

        let resolution = resolve_track_with_index(track, &index);
        match &resolution {
            EffectiveResolution::Approved { genre_id }
            | EffectiveResolution::Matched { genre_id, .. } => {
                assigned_count += 1;
                *direct_counts.entry(genre_id.clone()).or_insert(0) += 1;
            }
            EffectiveResolution::Missing => {
                if track.swipe_deferred {
                    missing_later += 1;
                } else {
                    missing_fresh += 1;
                }
            }
            EffectiveResolution::Unrecognized {
                raw_values,
                unrecognized_values,
                suggested_parent_ids,
            } => {
                unrecognized_count += 1;
                let primary_display = unrecognized_values
                    .first()
                    .or_else(|| raw_values.first())
                    .cloned()
                    .unwrap_or_default();
                let key = if unrecognized_values.len() == 1 && raw_values.len() == 1 {
                    normalize_label(&primary_display)
                } else {
                    let mut norms: Vec<String> =
                        raw_values.iter().map(|v| normalize_label(v)).collect();
                    norms.sort();
                    format!("multi:{}", norms.join(" | "))
                };
                let display = if raw_values.len() > 1 {
                    raw_values.join("; ")
                } else {
                    primary_display
                };
                let entry = groups.entry(key).or_insert_with(|| GroupBuilder {
                    display_value: display,
                    raw_variants: BTreeSet::new(),
                    track_ids: Vec::new(),
                    kind: "unrecognized".to_owned(),
                    suggested_parent_ids: BTreeSet::new(),
                    candidate_genre_ids: BTreeSet::new(),
                    conflict_reason: None,
                });
                for rv in raw_values {
                    entry.raw_variants.insert(rv.clone());
                }
                entry.track_ids.push(track.id.clone());
                for pid in suggested_parent_ids {
                    entry.suggested_parent_ids.insert(pid.clone());
                }
            }
            EffectiveResolution::Conflict {
                raw_values,
                candidate_genre_ids,
                reason,
            } => {
                conflict_count += 1;
                let mut norms: Vec<String> =
                    raw_values.iter().map(|v| normalize_label(v)).collect();
                norms.sort();
                let key = format!("conflict:{}", norms.join(" | "));
                let display = raw_values.join("; ");
                let entry = groups.entry(key).or_insert_with(|| GroupBuilder {
                    display_value: display,
                    raw_variants: BTreeSet::new(),
                    track_ids: Vec::new(),
                    kind: "conflict".to_owned(),
                    suggested_parent_ids: BTreeSet::new(),
                    candidate_genre_ids: BTreeSet::new(),
                    conflict_reason: Some(reason.clone()),
                });
                for rv in raw_values {
                    entry.raw_variants.insert(rv.clone());
                }
                entry.track_ids.push(track.id.clone());
                for cid in candidate_genre_ids {
                    entry.candidate_genre_ids.insert(cid.clone());
                }
                if entry.conflict_reason.is_none() {
                    entry.conflict_reason = Some(reason.clone());
                }
            }
            EffectiveResolution::LockedFormat { .. } => {
                locked_format_count += 1;
            }
        }

        let id3_locked = !is_id3_standard_format(&track.format);

        resolved_tracks.push(ResolvedTrackView {
            id: track.id.clone(),
            canonical_path: track.canonical_path.clone(),
            root_id: track.root_id.clone(),
            filename: track.filename.clone(),
            folder_path: track.folder_path.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            mix: track.mix.clone(),
            release_album: track.release_album.clone(),
            label: track.label.clone(),
            year: track.year,
            bpm: track.bpm,
            musical_key: track.musical_key.clone(),
            source_links: track.source_links.clone(),
            playback_reports: track.playback_reports.clone(),
            duration_secs: track.duration_secs,
            format: track.format.clone(),
            detected_container: track.detected_container.clone(),
            extension_mismatch: track.extension_mismatch,
            codec: track.codec.clone(),
            sample_rate_hz: track.sample_rate_hz,
            bit_depth: track.bit_depth,
            bitrate_kbps: track.bitrate_kbps,
            bitrate_kind: track.bitrate_kind.clone(),
            channels: track.channels,
            has_artwork: track.has_artwork,
            integrated_lufs: track.integrated_lufs,
            true_peak_dbtp: track.true_peak_dbtp,
            replay_gain_db: track.replay_gain_db,
            modified_ms: track.modified_ms,
            original_genres: track.original_genres.clone(),
            previous_original_genres: track.previous_original_genres.clone(),
            source_tags_changed: track.source_tags_changed,
            approved_genre_id: track.approved_genre_id.clone(),
            swipe_deferred: track.swipe_deferred,
            availability: track.availability.clone(),
            file_size: track.file_size,
            id3_locked,
            resolution,
        });
    }

    let (paths, collisions) = build_genre_paths(genres);

    let mut genre_views: Vec<GenreView> = genres
        .iter()
        .map(|g| {
            let inclusive_count = index.inclusive_count(&g.id, &direct_counts);
            GenreView {
                id: g.id.clone(),
                name: g.name.clone(),
                parent_id: g.parent_id.clone(),
                sort_order: g.sort_order,
                full_path: paths.get(&g.id).cloned().unwrap_or_else(|| g.name.clone()),
                has_name_collision: collisions.contains(&g.id),
                direct_count: direct_counts.get(&g.id).copied().unwrap_or(0),
                inclusive_count,
            }
        })
        .collect();

    genre_views.sort_by(|a, b| {
        a.sort_order
            .cmp(&b.sort_order)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let mut review_groups: Vec<ReviewGroupView> = groups
        .into_iter()
        .map(|(key, gb)| ReviewGroupView {
            key,
            display_value: gb.display_value,
            raw_variants: gb.raw_variants.into_iter().collect(),
            count: gb.track_ids.len(),
            track_ids: gb.track_ids,
            kind: gb.kind,
            suggested_parent_ids: gb.suggested_parent_ids.into_iter().collect(),
            candidate_genre_ids: gb.candidate_genre_ids.into_iter().collect(),
            conflict_reason: gb.conflict_reason,
        })
        .collect();

    review_groups.sort_by(|a, b| {
        b.count.cmp(&a.count).then_with(|| {
            a.display_value
                .to_lowercase()
                .cmp(&b.display_value.to_lowercase())
        })
    });

    let counts = WorkspaceCounts {
        total: tracks.len(),
        assigned: assigned_count,
        missing_fresh,
        missing_later,
        unrecognized: unrecognized_count,
        conflict: conflict_count,
        locked_format: locked_format_count,
        unavailable: offline_count + unreadable_count,
        offline: offline_count,
        unreadable: unreadable_count,
        duplicates: 0,
    };

    (resolved_tracks, genre_views, review_groups, counts)
}
