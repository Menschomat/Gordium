use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use serde::Serialize;

use super::super::audio::{is_id3_standard_format, write_replaygain_tags_to_file};
use super::super::loudness::{
    LoudnessError, LoudnessMeasurement, analyze_file_loudness, compute_replaygain,
};
use super::super::model::{LoudnessSettings, TrackAvailability, WorkspaceSnapshot};
use super::super::progress::ProgressReporter;
use super::LibraryStore;

pub const MIN_TARGET_LUFS: f64 = -23.0;
pub const MAX_TARGET_LUFS: f64 = -5.0;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoudnessAnalysisReport {
    pub analyzed_count: usize,
    pub skipped_count: usize,
    pub failed: Vec<String>,
    pub was_canceled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayGainApplyReport {
    pub updated_count: usize,
    pub skipped_locked_count: usize,
    pub skipped_unanalyzed_count: usize,
    pub failed: Vec<String>,
}

fn clamp_target_lufs(value: f64) -> f64 {
    if !value.is_finite() {
        return -9.0;
    }
    let clamped = value.clamp(MIN_TARGET_LUFS, MAX_TARGET_LUFS);
    (clamped * 2.0).round() / 2.0
}

impl LibraryStore {
    pub fn update_loudness_settings(
        &self,
        mut settings: LoudnessSettings,
    ) -> Result<WorkspaceSnapshot, String> {
        settings.target_lufs = clamp_target_lufs(settings.target_lufs);

        let mut inner = self.lock()?;
        let before = inner.state.clone();
        inner.state.loudness = settings;
        Self::commit(&mut inner, None, Vec::new(), before)?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn analyze_tracks_loudness_with_progress(
        &self,
        track_ids: &[String],
        cancel_flag: &AtomicBool,
        progress: &ProgressReporter,
    ) -> Result<(LoudnessAnalysisReport, WorkspaceSnapshot), String> {
        cancel_flag.store(false, Ordering::Relaxed);
        let id_filter: HashSet<&str> = track_ids.iter().map(String::as_str).collect();

        let (targets, skipped_count) = {
            let inner = self.lock()?;
            let mut targets = Vec::new();
            let mut skipped = 0usize;
            for track in &inner.state.tracks {
                if !id_filter.is_empty() && !id_filter.contains(track.id.as_str()) {
                    continue;
                }
                if id_filter.is_empty() && track.integrated_lufs.is_some() {
                    continue;
                }
                if track.availability != TrackAvailability::Available
                    || !Path::new(&track.canonical_path).exists()
                {
                    skipped += 1;
                    continue;
                }
                targets.push((
                    track.id.clone(),
                    track.canonical_path.clone(),
                    track.filename.clone(),
                ));
            }
            (targets, skipped)
        };

        let total = targets.len();
        if total == 0 {
            let snap = self.get_snapshot()?;
            return Ok((
                LoudnessAnalysisReport {
                    analyzed_count: 0,
                    skipped_count,
                    failed: Vec::new(),
                    was_canceled: false,
                },
                snap,
            ));
        }

        let worker_count = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .saturating_sub(1)
            .clamp(1, 16)
            .min(total);

        progress.start(
            Some(total),
            Some(format!(
                "Measuring loudness ({worker_count} thread{})…",
                if worker_count == 1 { "" } else { "s" }
            )),
        );

        let next_idx = AtomicUsize::new(0);
        let completed_count = AtomicUsize::new(0);
        let canceled = AtomicBool::new(false);
        let targets_ref = &targets;

        let worker_outputs = std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(worker_count);
            for _ in 0..worker_count {
                let next_idx = &next_idx;
                let completed_count = &completed_count;
                let canceled = &canceled;
                handles.push(scope.spawn(move || {
                    let mut local_results = Vec::new();
                    let mut local_failed = Vec::new();
                    loop {
                        if cancel_flag.load(Ordering::Relaxed) {
                            canceled.store(true, Ordering::Relaxed);
                            break;
                        }
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        let Some((id, path_str, filename)) = targets_ref.get(idx) else {
                            break;
                        };
                        match analyze_file_loudness(Path::new(path_str), cancel_flag) {
                            Ok(measurement) => {
                                local_results.push((id.clone(), measurement));
                            }
                            Err(LoudnessError::Canceled) => {
                                canceled.store(true, Ordering::Relaxed);
                                break;
                            }
                            Err(LoudnessError::Failed(err)) => {
                                local_failed.push(format!("{filename}: {err}"));
                            }
                        }
                        let done = completed_count.fetch_add(1, Ordering::Relaxed) + 1;
                        progress.advance(done, Some(total), Some(filename.clone()));
                    }
                    (local_results, local_failed)
                }));
            }
            handles
                .into_iter()
                .filter_map(|h| h.join().ok())
                .collect::<Vec<_>>()
        });

        let mut results: HashMap<String, LoudnessMeasurement> = HashMap::new();
        let mut failed = Vec::new();
        for (local_results, local_failed) in worker_outputs {
            for (id, measurement) in local_results {
                results.insert(id, measurement);
            }
            failed.extend(local_failed);
        }
        let was_canceled = canceled.load(Ordering::Relaxed);

        let analyzed_count = results.len();
        if !results.is_empty() {
            progress.advance(total, Some(total), Some("Saving measurements…".to_owned()));
            let mut inner = self.lock()?;
            let before = inner.state.clone();
            for track in &mut inner.state.tracks {
                if let Some(m) = results.remove(&track.id) {
                    track.integrated_lufs = Some(m.integrated_lufs);
                    track.true_peak_dbtp = Some(m.true_peak_dbtp);
                }
            }
            Self::commit(&mut inner, None, Vec::new(), before)?;
            let snap = Self::build_snapshot(&inner);
            return Ok((
                LoudnessAnalysisReport {
                    analyzed_count,
                    skipped_count,
                    failed,
                    was_canceled,
                },
                snap,
            ));
        }

        let snap = self.get_snapshot()?;
        Ok((
            LoudnessAnalysisReport {
                analyzed_count: 0,
                skipped_count,
                failed,
                was_canceled,
            },
            snap,
        ))
    }

    pub fn apply_replaygain_with_progress(
        &self,
        track_ids: &[String],
        target_lufs: f64,
        prevent_clipping: bool,
        progress: &ProgressReporter,
    ) -> Result<(ReplayGainApplyReport, WorkspaceSnapshot), String> {
        let target_lufs = clamp_target_lufs(target_lufs);
        let id_filter: HashSet<&str> = track_ids.iter().map(String::as_str).collect();
        if id_filter.is_empty() {
            let snap = self.get_snapshot()?;
            return Ok((
                ReplayGainApplyReport {
                    updated_count: 0,
                    skipped_locked_count: 0,
                    skipped_unanalyzed_count: 0,
                    failed: Vec::new(),
                },
                snap,
            ));
        }

        let total = id_filter.len();
        progress.start(Some(total), Some("Writing ReplayGain tags…".to_owned()));

        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let mut updated_count = 0usize;
        let mut skipped_locked_count = 0usize;
        let mut skipped_unanalyzed_count = 0usize;
        let mut failed = Vec::new();
        let mut processed = 0usize;

        for track in &mut inner.state.tracks {
            if !id_filter.contains(track.id.as_str()) {
                continue;
            }
            processed += 1;
            progress.advance(processed, Some(total), Some(track.filename.clone()));

            if !is_id3_standard_format(&track.format) {
                skipped_locked_count += 1;
                continue;
            }
            let (Some(lufs), Some(peak_dbtp)) = (track.integrated_lufs, track.true_peak_dbtp)
            else {
                skipped_unanalyzed_count += 1;
                continue;
            };
            if track.availability != TrackAvailability::Available
                || !Path::new(&track.canonical_path).exists()
            {
                failed.push(format!("{}: file is offline or missing", track.filename));
                continue;
            }

            let measured = LoudnessMeasurement {
                integrated_lufs: lufs,
                true_peak_dbtp: peak_dbtp,
            };
            let (gain_db, peak_linear) =
                compute_replaygain(&measured, target_lufs, prevent_clipping);

            match write_replaygain_tags_to_file(
                Path::new(&track.canonical_path),
                gain_db,
                peak_linear,
            ) {
                Ok(()) => {
                    track.replay_gain_db = Some(gain_db);
                    updated_count += 1;
                }
                Err(err) => {
                    failed.push(format!("{}: {err}", track.filename));
                }
            }
        }

        if updated_count > 0 {
            progress.advance(total, Some(total), Some("Saving library…".to_owned()));
            Self::commit(
                &mut inner,
                Some(format!(
                    "Write ReplayGain tags for {updated_count} track(s)"
                )),
                Vec::new(),
                before,
            )?;
        }

        let snap = Self::build_snapshot(&inner);
        Ok((
            ReplayGainApplyReport {
                updated_count,
                skipped_locked_count,
                skipped_unanalyzed_count,
                failed,
            },
            snap,
        ))
    }
}
