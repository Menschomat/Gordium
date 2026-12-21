use std::collections::HashSet;
use std::path::Path;

use uuid::Uuid;

use super::super::audio::{is_id3_standard_format, write_genre_tags_to_file};
use super::super::model::{
    GenreNode, GenreRule, ImpactPreview, ResolutionAction, ResolutionRequest, RuleKind,
    TrackAvailability, WorkspaceSnapshot,
};
use super::super::progress::ProgressReporter;
use super::super::resolution::{
    clean_display_name, collect_descendant_ids, normalize_label, resolve_track,
};
use super::{LibraryStore, StoreInner};

impl LibraryStore {
    fn validate_sibling_unique(
        genres: &[GenreNode],
        name: &str,
        parent_id: Option<&str>,
        exclude_id: Option<&str>,
    ) -> Result<String, String> {
        let cleaned = clean_display_name(name);
        if cleaned.is_empty() {
            return Err("Genre name cannot be blank.".to_owned());
        }
        let norm = normalize_label(&cleaned);
        let duplicate = genres.iter().any(|g| {
            if exclude_id.is_some_and(|ex| ex == g.id) {
                return false;
            }
            g.parent_id.as_deref() == parent_id && normalize_label(&g.name) == norm
        });
        if duplicate {
            return Err(format!(
                "A genre named \"{cleaned}\" already exists at this level."
            ));
        }
        Ok(cleaned)
    }

    pub fn seed_example_genres(&self) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        if !inner.state.genres.is_empty() {
            return Err("Examples can only be added to an empty genre tree.".to_owned());
        }
        let before = inner.state.clone();
        let mut created = Vec::new();
        for (i, name) in ["House", "Techno", "Breaks"].iter().enumerate() {
            let id = Uuid::new_v4().to_string();
            created.push(id.clone());
            inner.state.genres.push(GenreNode {
                id,
                name: (*name).to_owned(),
                parent_id: None,
                sort_order: i as i32,
            });
        }
        Self::commit(
            &mut inner,
            Some("Add example genres".to_owned()),
            created,
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn create_genre(
        &self,
        name: &str,
        parent_id: Option<String>,
    ) -> Result<(GenreNode, WorkspaceSnapshot), String> {
        let mut inner = self.lock()?;
        if let Some(ref pid) = parent_id
            && !inner.state.genres.iter().any(|g| g.id == *pid)
        {
            return Err("Selected parent genre does not exist.".to_owned());
        }
        let cleaned =
            Self::validate_sibling_unique(&inner.state.genres, name, parent_id.as_deref(), None)?;

        let before = inner.state.clone();
        let next_order = inner
            .state
            .genres
            .iter()
            .filter(|g| g.parent_id == parent_id)
            .map(|g| g.sort_order + 1)
            .max()
            .unwrap_or(0);

        let node = GenreNode {
            id: Uuid::new_v4().to_string(),
            name: cleaned.clone(),
            parent_id,
            sort_order: next_order,
        };
        let created_id = node.id.clone();
        inner.state.genres.push(node.clone());
        Self::commit(
            &mut inner,
            Some(format!("Add genre \"{cleaned}\"")),
            vec![created_id],
            before,
        )?;
        Ok((node, Self::build_snapshot(&inner)))
    }

    #[cfg(test)]
    pub fn rename_genre(
        &self,
        genre_id: &str,
        new_name: &str,
    ) -> Result<WorkspaceSnapshot, String> {
        self.rename_genre_with_progress(genre_id, new_name, &ProgressReporter::noop())
    }

    pub fn rename_genre_with_progress(
        &self,
        genre_id: &str,
        new_name: &str,
        progress: &ProgressReporter,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let parent_id = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == genre_id)
            .ok_or_else(|| "Genre not found.".to_owned())?
            .parent_id
            .clone();
        let cleaned = Self::validate_sibling_unique(
            &inner.state.genres,
            new_name,
            parent_id.as_deref(),
            Some(genre_id),
        )?;

        let before = inner.state.clone();
        let mut old_name = String::new();
        if let Some(node) = inner.state.genres.iter_mut().find(|g| g.id == genre_id) {
            old_name = node.name.clone();
            node.name = cleaned.clone();
        }
        // Write the renamed genre directly to standard files that have it approved.
        let total = inner
            .state
            .tracks
            .iter()
            .filter(|t| {
                t.approved_genre_id.as_deref() == Some(genre_id)
                    && is_id3_standard_format(&t.format)
                    && t.availability == TrackAvailability::Available
            })
            .count();
        if total > 0 {
            progress.start(Some(total), Some(format!("Renaming to \"{cleaned}\"…")));
        }
        let mut step = 0usize;
        for track in &mut inner.state.tracks {
            if track.approved_genre_id.as_deref() == Some(genre_id)
                && is_id3_standard_format(&track.format)
                && track.availability == TrackAvailability::Available
            {
                step += 1;
                progress.advance(step, Some(total), Some(track.filename.clone()));
                let p = Path::new(&track.canonical_path);
                if p.exists() {
                    if let Err(err) = write_genre_tags_to_file(p, std::slice::from_ref(&cleaned)) {
                        inner.state = before;
                        return Err(err);
                    }
                    track.original_genres = vec![cleaned.clone()];
                    track.source_tags_changed = false;
                }
            }
        }
        progress.advance(total, Some(total), Some("Saving library…".to_owned()));
        Self::commit(
            &mut inner,
            Some(format!("Rename \"{old_name}\" to \"{cleaned}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn move_genre(
        &self,
        genre_id: &str,
        new_parent_id: Option<String>,
        new_index: Option<usize>,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let target_genre = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == genre_id)
            .cloned()
            .ok_or_else(|| "Genre not found.".to_owned())?;

        if let Some(ref pid) = new_parent_id {
            if pid == genre_id {
                return Err("A genre cannot be moved inside itself.".to_owned());
            }
            if !inner.state.genres.iter().any(|g| g.id == *pid) {
                return Err("Destination parent genre does not exist.".to_owned());
            }
            let descendants = collect_descendant_ids(genre_id, &inner.state.genres);
            if descendants.contains(pid) {
                return Err("Cannot move a genre into one of its descendants.".to_owned());
            }
        }

        Self::validate_sibling_unique(
            &inner.state.genres,
            &target_genre.name,
            new_parent_id.as_deref(),
            Some(genre_id),
        )?;

        let before = inner.state.clone();
        if let Some(node) = inner.state.genres.iter_mut().find(|g| g.id == genre_id) {
            node.parent_id = new_parent_id.clone();
        }

        // Re-sequence sibling sort_order deterministically.
        let mut siblings: Vec<(usize, i32, String)> = inner
            .state
            .genres
            .iter()
            .enumerate()
            .filter(|(_, g)| g.parent_id == new_parent_id && g.id != genre_id)
            .map(|(idx, g)| (idx, g.sort_order, g.name.to_lowercase()))
            .collect();
        siblings.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)));

        let mut ordered_indices: Vec<usize> = siblings.into_iter().map(|(idx, _, _)| idx).collect();
        if let Some(self_idx) = inner.state.genres.iter().position(|g| g.id == genre_id) {
            let insert_at = new_index
                .unwrap_or(ordered_indices.len())
                .min(ordered_indices.len());
            ordered_indices.insert(insert_at, self_idx);
        }
        for (order, idx) in ordered_indices.into_iter().enumerate() {
            inner.state.genres[idx].sort_order = order as i32;
        }

        Self::commit(
            &mut inner,
            Some(format!("Move genre \"{}\"", target_genre.name)),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn preview_merge_genre(
        &self,
        source_id: &str,
        target_id: &str,
    ) -> Result<ImpactPreview, String> {
        let inner = self.lock()?;
        Self::preview_merge_genre_inner(&inner, source_id, target_id)
    }

    fn preview_merge_genre_inner(
        inner: &StoreInner,
        source_id: &str,
        target_id: &str,
    ) -> Result<ImpactPreview, String> {
        let source = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == source_id)
            .ok_or_else(|| "Source genre not found.".to_owned())?;
        let target = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == target_id)
            .ok_or_else(|| "Target genre not found.".to_owned())?;
        if source_id == target_id {
            return Err("Cannot merge a genre into itself.".to_owned());
        }
        let descendants = collect_descendant_ids(source_id, &inner.state.genres);
        if descendants.contains(target_id) {
            return Err("Cannot merge a parent genre into its own descendant.".to_owned());
        }

        let affected_tracks: Vec<String> = inner
            .state
            .tracks
            .iter()
            .filter(|t| t.approved_genre_id.as_deref() == Some(source_id))
            .map(|t| t.title.clone().unwrap_or_else(|| t.filename.clone()))
            .collect();
        let affected_child_count = inner
            .state
            .genres
            .iter()
            .filter(|g| g.parent_id.as_deref() == Some(source_id))
            .count();
        let affected_rule_count = inner
            .state
            .rules
            .iter()
            .filter(|r| r.target_genre_id == source_id)
            .count();
        let affected_pin_count = inner
            .state
            .pinned_genre_ids
            .iter()
            .filter(|id| id.as_str() == source_id)
            .count();

        let mut conflict_warnings = Vec::new();
        for child in inner
            .state
            .genres
            .iter()
            .filter(|g| g.parent_id.as_deref() == Some(source_id))
        {
            if inner.state.genres.iter().any(|g| {
                g.parent_id.as_deref() == Some(target_id)
                    && normalize_label(&g.name) == normalize_label(&child.name)
            }) {
                conflict_warnings.push(format!(
                    "Child \"{}\" collides with an existing child under \"{}\".",
                    child.name, target.name
                ));
            }
        }

        Ok(ImpactPreview {
            title: format!("Merge \"{}\" into \"{}\"", source.name, target.name),
            affected_track_count: affected_tracks.len(),
            affected_track_names: affected_tracks.into_iter().take(12).collect(),
            affected_child_count,
            affected_rule_count,
            affected_pin_count,
            newly_matched_track_count: 0,
            conflict_warnings,
        })
    }

    #[cfg(test)]
    pub fn merge_genre(
        &self,
        source_id: &str,
        target_id: &str,
    ) -> Result<WorkspaceSnapshot, String> {
        self.merge_genre_with_progress(source_id, target_id, &ProgressReporter::noop())
    }

    pub fn merge_genre_with_progress(
        &self,
        source_id: &str,
        target_id: &str,
        progress: &ProgressReporter,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let preview = Self::preview_merge_genre_inner(&inner, source_id, target_id)?;
        if !preview.conflict_warnings.is_empty() {
            return Err(preview.conflict_warnings.join(" "));
        }
        let before = inner.state.clone();
        let source_name = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == source_id)
            .map(|g| g.name.clone())
            .ok_or_else(|| "Source genre not found.".to_owned())?;
        let target_name = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == target_id)
            .map(|g| g.name.clone())
            .ok_or_else(|| "Target genre not found.".to_owned())?;

        let total = inner
            .state
            .tracks
            .iter()
            .filter(|t| {
                t.approved_genre_id.as_deref() == Some(source_id)
                    && is_id3_standard_format(&t.format)
                    && t.availability == TrackAvailability::Available
            })
            .count();
        if total > 0 {
            progress.start(
                Some(total),
                Some(format!("Merging into \"{target_name}\"…")),
            );
        }
        let mut step = 0usize;
        for track in &mut inner.state.tracks {
            if track.approved_genre_id.as_deref() == Some(source_id) {
                if is_id3_standard_format(&track.format)
                    && track.availability == TrackAvailability::Available
                {
                    step += 1;
                    progress.advance(step, Some(total), Some(track.filename.clone()));
                    let p = Path::new(&track.canonical_path);
                    if p.exists() {
                        if let Err(err) =
                            write_genre_tags_to_file(p, std::slice::from_ref(&target_name))
                        {
                            inner.state = before;
                            return Err(err);
                        }
                        track.original_genres = vec![target_name.clone()];
                        track.source_tags_changed = false;
                    }
                }
                track.approved_genre_id = Some(target_id.to_owned());
            }
        }
        for genre in &mut inner.state.genres {
            if genre.parent_id.as_deref() == Some(source_id) {
                genre.parent_id = Some(target_id.to_owned());
            }
        }
        for rule in &mut inner.state.rules {
            if rule.target_genre_id == source_id {
                rule.target_genre_id = target_id.to_owned();
            }
        }
        let mut dedup_pins = Vec::new();
        for pid in &inner.state.pinned_genre_ids {
            let mapped = if pid == source_id { target_id } else { pid };
            if !dedup_pins.contains(&mapped.to_owned()) {
                dedup_pins.push(mapped.to_owned());
            }
        }
        inner.state.pinned_genre_ids = dedup_pins;
        inner.state.genres.retain(|g| g.id != source_id);

        progress.advance(total, Some(total), Some("Saving library…".to_owned()));
        Self::commit(
            &mut inner,
            Some(format!("Merge \"{source_name}\" into \"{target_name}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn preview_delete_genre(
        &self,
        genre_id: &str,
        reassign_to: Option<String>,
    ) -> Result<ImpactPreview, String> {
        let inner = self.lock()?;
        Self::preview_delete_genre_inner(&inner, genre_id, reassign_to)
    }

    fn preview_delete_genre_inner(
        inner: &StoreInner,
        genre_id: &str,
        reassign_to: Option<String>,
    ) -> Result<ImpactPreview, String> {
        let genre = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == genre_id)
            .ok_or_else(|| "Genre not found.".to_owned())?;

        if let Some(ref dest) = reassign_to {
            if dest == genre_id {
                return Err("Cannot reassign to the genre being removed.".to_owned());
            }
            if !inner.state.genres.iter().any(|g| g.id == *dest) {
                return Err("Reassignment destination genre does not exist.".to_owned());
            }
        }

        let affected_tracks: Vec<String> = inner
            .state
            .tracks
            .iter()
            .filter(|t| t.approved_genre_id.as_deref() == Some(genre_id))
            .map(|t| t.title.clone().unwrap_or_else(|| t.filename.clone()))
            .collect();
        let affected_child_count = inner
            .state
            .genres
            .iter()
            .filter(|g| g.parent_id.as_deref() == Some(genre_id))
            .count();
        let affected_rule_count = inner
            .state
            .rules
            .iter()
            .filter(|r| r.target_genre_id == genre_id)
            .count();
        let affected_pin_count = inner
            .state
            .pinned_genre_ids
            .iter()
            .filter(|id| id.as_str() == genre_id)
            .count();

        let mut conflict_warnings = Vec::new();
        if let Some(ref dest) = reassign_to {
            for child in inner
                .state
                .genres
                .iter()
                .filter(|g| g.parent_id.as_deref() == Some(genre_id))
            {
                if inner.state.genres.iter().any(|g| {
                    g.parent_id.as_deref() == Some(dest.as_str())
                        && normalize_label(&g.name) == normalize_label(&child.name)
                }) {
                    conflict_warnings.push(format!(
                        "Child \"{}\" collides with a sibling under the destination.",
                        child.name
                    ));
                }
            }
        } else if affected_child_count > 0 {
            let parent = genre.parent_id.as_deref();
            for child in inner
                .state
                .genres
                .iter()
                .filter(|g| g.parent_id.as_deref() == Some(genre_id))
            {
                if inner.state.genres.iter().any(|g| {
                    g.parent_id.as_deref() == parent
                        && g.id != genre_id
                        && normalize_label(&g.name) == normalize_label(&child.name)
                }) {
                    conflict_warnings.push(format!(
                        "Promoting child \"{}\" collides with an existing sibling.",
                        child.name
                    ));
                }
            }
        }

        let action_label = if let Some(ref dest) = reassign_to {
            let dest_name = inner
                .state
                .genres
                .iter()
                .find(|g| g.id == *dest)
                .map(|g| g.name.as_str())
                .unwrap_or("destination");
            format!("Remove \"{}\" and reassign to \"{dest_name}\"", genre.name)
        } else {
            format!("Remove \"{}\" (return tracks to unresolved)", genre.name)
        };

        Ok(ImpactPreview {
            title: action_label,
            affected_track_count: affected_tracks.len(),
            affected_track_names: affected_tracks.into_iter().take(12).collect(),
            affected_child_count,
            affected_rule_count,
            affected_pin_count,
            newly_matched_track_count: 0,
            conflict_warnings,
        })
    }

    pub fn delete_genre_with_progress(
        &self,
        genre_id: &str,
        reassign_to: Option<String>,
        progress: &ProgressReporter,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let preview = Self::preview_delete_genre_inner(&inner, genre_id, reassign_to.clone())?;
        if !preview.conflict_warnings.is_empty() {
            return Err(preview.conflict_warnings.join(" "));
        }
        let before = inner.state.clone();
        let (name, parent_id) = {
            let g = inner
                .state
                .genres
                .iter()
                .find(|g| g.id == genre_id)
                .ok_or_else(|| "Genre not found.".to_owned())?;
            (g.name.clone(), g.parent_id.clone())
        };

        let reassign_name = reassign_to.as_ref().and_then(|dest| {
            inner
                .state
                .genres
                .iter()
                .find(|g| g.id == *dest)
                .map(|g| g.name.clone())
        });

        let total = inner
            .state
            .tracks
            .iter()
            .filter(|t| {
                t.approved_genre_id.as_deref() == Some(genre_id)
                    && is_id3_standard_format(&t.format)
                    && t.availability == TrackAvailability::Available
            })
            .count();
        if total > 0 {
            progress.start(Some(total), Some(format!("Removing \"{name}\"…")));
        }
        let mut step = 0usize;
        // Reassign tracks explicitly or return them to unresolved state, updating tags in place.
        for track in &mut inner.state.tracks {
            if track.approved_genre_id.as_deref() == Some(genre_id) {
                if is_id3_standard_format(&track.format)
                    && track.availability == TrackAvailability::Available
                {
                    step += 1;
                    progress.advance(step, Some(total), Some(track.filename.clone()));
                    let p = Path::new(&track.canonical_path);
                    if p.exists() {
                        let new_genres = reassign_name.clone().into_iter().collect::<Vec<_>>();
                        if let Err(err) = write_genre_tags_to_file(p, &new_genres) {
                            inner.state = before;
                            return Err(err);
                        }
                        track.original_genres = new_genres;
                        track.source_tags_changed = false;
                    }
                }
                track.approved_genre_id = reassign_to.clone();
            }
        }
        // Reparent children to reassignment destination or former parent (no silent recursive deletion).
        let child_new_parent = reassign_to.clone().or(parent_id);
        for genre in &mut inner.state.genres {
            if genre.parent_id.as_deref() == Some(genre_id) {
                genre.parent_id = child_new_parent.clone();
            }
        }
        // Update or remove rules targeting this genre.
        if let Some(ref dest) = reassign_to {
            for rule in &mut inner.state.rules {
                if rule.target_genre_id == genre_id {
                    rule.target_genre_id = dest.clone();
                }
            }
        } else {
            inner.state.rules.retain(|r| r.target_genre_id != genre_id);
        }
        // Update or remove pins targeting this genre.
        if let Some(ref dest) = reassign_to {
            let mut dedup_pins = Vec::new();
            for pid in &inner.state.pinned_genre_ids {
                let mapped = if pid == genre_id { dest } else { pid };
                if !dedup_pins.contains(&mapped.to_owned()) {
                    dedup_pins.push(mapped.to_owned());
                }
            }
            inner.state.pinned_genre_ids = dedup_pins;
        } else {
            inner.state.pinned_genre_ids.retain(|id| id != genre_id);
        }
        inner.state.genres.retain(|g| g.id != genre_id);

        Self::commit(
            &mut inner,
            Some(format!("Remove genre \"{name}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn preview_resolution(&self, req: &ResolutionRequest) -> Result<ImpactPreview, String> {
        let inner = self.lock()?;
        if req.track_ids.is_empty() {
            return Err("Select at least one track to resolve.".to_owned());
        }
        let selected: HashSet<&str> = req.track_ids.iter().map(String::as_str).collect();
        let affected_names: Vec<String> = inner
            .state
            .tracks
            .iter()
            .filter(|t| selected.contains(t.id.as_str()))
            .map(|t| t.title.clone().unwrap_or_else(|| t.filename.clone()))
            .collect();

        let mut conflict_warnings = Vec::new();
        let mut newly_matched_track_count = 0usize;
        let title = match &req.decision {
            ResolutionAction::AddGenre { name, parent_id } => {
                let cleaned = Self::validate_sibling_unique(
                    &inner.state.genres,
                    name,
                    parent_id.as_deref(),
                    None,
                )?;
                let norm = normalize_label(&cleaned);

                // Warn if an existing rule already maps this normalized label elsewhere.
                for rule in &inner.state.rules {
                    if rule.normalized_source == norm {
                        conflict_warnings.push(format!(
                            "A saved rule already maps \"{}\" to another genre; creating \"{cleaned}\" will trigger conflict review for matching untagged/unapproved files.",
                            rule.source_value
                        ));
                    }
                }

                // Count unselected tracks that would newly match this exact canonical genre.
                let mut sim_genres = inner.state.genres.clone();
                sim_genres.push(GenreNode {
                    id: "__preview__".to_owned(),
                    name: cleaned.clone(),
                    parent_id: parent_id.clone(),
                    sort_order: 9999,
                });
                for track in &inner.state.tracks {
                    if selected.contains(track.id.as_str()) {
                        continue;
                    }
                    let before_res = resolve_track(track, &inner.state.genres, &inner.state.rules);
                    let after_res = resolve_track(track, &sim_genres, &inner.state.rules);
                    if before_res.resolved_genre_id().is_none()
                        && after_res.resolved_genre_id() == Some("__preview__")
                    {
                        newly_matched_track_count += 1;
                    }
                }

                if let Some(pid) = parent_id {
                    let parent_name = inner
                        .state
                        .genres
                        .iter()
                        .find(|g| g.id == *pid)
                        .map(|g| g.name.as_str())
                        .unwrap_or("parent");
                    format!("Add \"{cleaned}\" under \"{parent_name}\" and assign")
                } else {
                    format!("Add \"{cleaned}\" as top-level genre and assign")
                }
            }
            ResolutionAction::AssignExisting {
                genre_id,
                remember_rule,
            } => {
                let target = inner
                    .state
                    .genres
                    .iter()
                    .find(|g| g.id == *genre_id)
                    .ok_or_else(|| "Selected genre does not exist.".to_owned())?;
                if let Some(kind) = remember_rule {
                    let kind_label = match kind {
                        RuleKind::Alias => "alias",
                        RuleKind::BroadMapping => "broad mapping",
                    };
                    format!("Assign to \"{}\" and remember as {kind_label}", target.name)
                } else {
                    format!("Assign to \"{}\"", target.name)
                }
            }
        };

        Ok(ImpactPreview {
            title,
            affected_track_count: affected_names.len(),
            affected_track_names: affected_names.into_iter().take(12).collect(),
            affected_child_count: 0,
            affected_rule_count: match &req.decision {
                ResolutionAction::AssignExisting {
                    remember_rule: Some(_),
                    ..
                } => 1,
                _ => 0,
            },
            affected_pin_count: 0,
            newly_matched_track_count,
            conflict_warnings,
        })
    }

    #[cfg(test)]
    pub fn apply_resolution(&self, req: ResolutionRequest) -> Result<WorkspaceSnapshot, String> {
        self.apply_resolution_with_progress(req, &ProgressReporter::noop())
    }

    pub fn apply_resolution_with_progress(
        &self,
        req: ResolutionRequest,
        progress: &ProgressReporter,
    ) -> Result<WorkspaceSnapshot, String> {
        if req.track_ids.is_empty() {
            return Err("Select at least one track to resolve.".to_owned());
        }
        let mut inner = self.lock()?;
        let selected: HashSet<&str> = req.track_ids.iter().map(String::as_str).collect();
        let eligible_count = inner
            .state
            .tracks
            .iter()
            .filter(|t| selected.contains(t.id.as_str()) && is_id3_standard_format(&t.format))
            .count();
        if eligible_count == 0 {
            return Err(
                "Selected tracks are in a non-ID3-standard format. Convert them to AIFF first."
                    .to_owned(),
            );
        }
        let before = inner.state.clone();
        let mut created_genre_ids = Vec::new();
        let label: String;

        let (target_genre_id, target_genre_name) = match req.decision {
            ResolutionAction::AddGenre { name, parent_id } => {
                if let Some(ref pid) = parent_id
                    && !inner.state.genres.iter().any(|g| g.id == *pid)
                {
                    return Err("Selected parent genre does not exist.".to_owned());
                }
                let cleaned = Self::validate_sibling_unique(
                    &inner.state.genres,
                    &name,
                    parent_id.as_deref(),
                    None,
                )?;
                let next_order = inner
                    .state
                    .genres
                    .iter()
                    .filter(|g| g.parent_id == parent_id)
                    .map(|g| g.sort_order + 1)
                    .max()
                    .unwrap_or(0);
                let new_id = Uuid::new_v4().to_string();
                created_genre_ids.push(new_id.clone());
                inner.state.genres.push(GenreNode {
                    id: new_id.clone(),
                    name: cleaned.clone(),
                    parent_id,
                    sort_order: next_order,
                });
                label = format!("Add \"{cleaned}\" and assign {eligible_count} track(s)");
                (new_id, cleaned)
            }
            ResolutionAction::AssignExisting {
                genre_id,
                remember_rule,
            } => {
                let target_name = inner
                    .state
                    .genres
                    .iter()
                    .find(|g| g.id == genre_id)
                    .map(|g| g.name.clone())
                    .ok_or_else(|| "Selected genre does not exist.".to_owned())?;

                if let Some(kind) = remember_rule {
                    let norm = normalize_label(&req.group_key);
                    if !norm.is_empty()
                        && !norm.starts_with("multi:")
                        && !norm.starts_with("conflict:")
                    {
                        let source_display = inner
                            .state
                            .tracks
                            .iter()
                            .filter(|t| selected.contains(t.id.as_str()))
                            .flat_map(|t| t.original_genres.iter())
                            .find(|raw| normalize_label(raw) == norm)
                            .cloned()
                            .unwrap_or_else(|| req.group_key.clone());

                        if let Some(existing_rule) = inner
                            .state
                            .rules
                            .iter_mut()
                            .find(|r| r.normalized_source == norm)
                        {
                            existing_rule.target_genre_id = genre_id.clone();
                            existing_rule.kind = kind;
                            existing_rule.source_value = source_display;
                        } else {
                            inner.state.rules.push(GenreRule {
                                id: Uuid::new_v4().to_string(),
                                source_value: source_display,
                                normalized_source: norm,
                                target_genre_id: genre_id.clone(),
                                kind,
                            });
                        }
                    }
                }
                label = format!("Assign {eligible_count} track(s) to \"{target_name}\"");
                (genre_id, target_name)
            }
        };

        progress.start(
            Some(eligible_count),
            Some(format!("Assigning \"{target_genre_name}\"…")),
        );
        let mut step = 0usize;
        for track in &mut inner.state.tracks {
            if selected.contains(track.id.as_str()) && is_id3_standard_format(&track.format) {
                step += 1;
                progress.advance(step, Some(eligible_count), Some(track.filename.clone()));
                let p = Path::new(&track.canonical_path);
                if track.availability == TrackAvailability::Available && p.exists() {
                    if let Err(err) =
                        write_genre_tags_to_file(p, std::slice::from_ref(&target_genre_name))
                    {
                        inner.state = before;
                        return Err(err);
                    }
                    track.original_genres = vec![target_genre_name.clone()];
                    track.source_tags_changed = false;
                }
                track.approved_genre_id = Some(target_genre_id.clone());
                track.swipe_deferred = false;
            }
        }

        progress.advance(
            eligible_count,
            Some(eligible_count),
            Some("Saving library…".to_owned()),
        );
        Self::commit(&mut inner, Some(label), created_genre_ids, before)?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn create_rule(
        &self,
        source_value: &str,
        target_genre_id: &str,
        kind: RuleKind,
    ) -> Result<WorkspaceSnapshot, String> {
        let cleaned = clean_display_name(source_value);
        if cleaned.is_empty() {
            return Err("Rule source text cannot be blank.".to_owned());
        }
        let norm = normalize_label(&cleaned);
        let mut inner = self.lock()?;
        let target_name = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == target_genre_id)
            .map(|g| g.name.clone())
            .ok_or_else(|| "Target genre does not exist.".to_owned())?;
        if inner
            .state
            .rules
            .iter()
            .any(|r| r.normalized_source == norm && r.target_genre_id == target_genre_id)
        {
            return Err(format!(
                "A rule mapping \"{cleaned}\" to \"{target_name}\" already exists."
            ));
        }

        let before = inner.state.clone();
        inner.state.rules.push(GenreRule {
            id: Uuid::new_v4().to_string(),
            source_value: cleaned.clone(),
            normalized_source: norm,
            target_genre_id: target_genre_id.to_owned(),
            kind,
        });
        Self::commit(
            &mut inner,
            Some(format!("Add mapping \"{cleaned}\" → \"{target_name}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn update_rule(
        &self,
        rule_id: &str,
        source_value: &str,
        target_genre_id: &str,
        kind: RuleKind,
    ) -> Result<WorkspaceSnapshot, String> {
        let cleaned = clean_display_name(source_value);
        if cleaned.is_empty() {
            return Err("Rule source text cannot be blank.".to_owned());
        }
        let norm = normalize_label(&cleaned);
        let mut inner = self.lock()?;
        if !inner.state.genres.iter().any(|g| g.id == target_genre_id) {
            return Err("Target genre does not exist.".to_owned());
        }
        if !inner.state.rules.iter().any(|r| r.id == rule_id) {
            return Err("Rule not found.".to_owned());
        }
        let before = inner.state.clone();
        if let Some(rule) = inner.state.rules.iter_mut().find(|r| r.id == rule_id) {
            rule.source_value = cleaned.clone();
            rule.normalized_source = norm;
            rule.target_genre_id = target_genre_id.to_owned();
            rule.kind = kind;
        }
        Self::commit(
            &mut inner,
            Some(format!("Update mapping \"{cleaned}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn delete_rule(&self, rule_id: &str) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let source_value = inner
            .state
            .rules
            .iter()
            .find(|r| r.id == rule_id)
            .map(|r| r.source_value.clone())
            .ok_or_else(|| "Rule not found.".to_owned())?;
        let before = inner.state.clone();
        inner.state.rules.retain(|r| r.id != rule_id);
        Self::commit(
            &mut inner,
            Some(format!("Remove mapping \"{source_value}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }
}
