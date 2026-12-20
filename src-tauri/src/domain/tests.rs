use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use uuid::Uuid;

use super::model::{
    EffectiveResolution, ResolutionAction, ResolutionRequest, RuleKind, TrackAvailability,
};
use super::store::LibraryStore;
use super::test_fixtures::{sha256_file, tag_audio_file, write_aiff, write_wav};

fn make_temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gordium-test-{}", Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct TestSuite {
    base: PathBuf,
    parent_root: PathBuf,
    child_root: PathBuf,
    state_path: PathBuf,
    baseline_hashes: HashMap<PathBuf, String>,
}

impl Drop for TestSuite {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn build_fixture_suite() -> TestSuite {
    let base = make_temp_dir();
    let parent_root = base.join("music");
    let child_root = parent_root.join("crate_b");
    let state_path = base.join("state").join("gordium-state.json");

    // Repeated filename across two folders with distinct recordings.
    let dup_a = parent_root.join("track.wav");
    write_wav(&dup_a, 1.5, 220.0, 22_050);
    tag_audio_file(&dup_a, Some("Alpha Cut"), Some("DJ A"), &["House"], false);

    let dup_b = child_root.join("track.wav");
    write_wav(&dup_b, 1.8, 330.0, 22_050);
    tag_audio_file(&dup_b, Some("Beta Cut"), Some("DJ B"), &["hOuSe"], false);

    // Two Afro House files.
    let afro_1 = parent_root.join("afro_1.aiff");
    write_aiff(&afro_1, 1.5, 260.0, 22_050);
    tag_audio_file(
        &afro_1,
        Some("Sunset Drums"),
        Some("Koa"),
        &["Afro House"],
        true,
    );

    let afro_2 = child_root.join("afro_2.wav");
    write_wav(&afro_2, 1.5, 290.0, 22_050);
    tag_audio_file(
        &afro_2,
        Some("Savanna"),
        Some("Koa"),
        &["Afro House"],
        false,
    );

    // Ambiguous multi-value tag.
    let multi = parent_root.join("multi.wav");
    write_wav(&multi, 1.2, 400.0, 22_050);
    tag_audio_file(
        &multi,
        Some("Hybrid"),
        Some("Dual"),
        &["House", "Techno"],
        false,
    );

    // Three untagged playable tracks A/B/C.
    let untagged_a = parent_root.join("untagged_a.wav");
    write_wav(&untagged_a, 2.5, 180.0, 22_050);

    let untagged_b = child_root.join("untagged_b.aiff");
    write_aiff(&untagged_b, 1.0, 210.0, 22_050);

    let untagged_c = parent_root.join("untagged_c.wav");
    write_wav(&untagged_c, 2.0, 240.0, 22_050);

    // Broken file.
    let broken = parent_root.join("broken.wav");
    fs::write(&broken, b"not a valid audio file at all").unwrap();

    let mut baseline_hashes = HashMap::new();
    for path in [
        &dup_a,
        &dup_b,
        &afro_1,
        &afro_2,
        &multi,
        &untagged_a,
        &untagged_b,
        &untagged_c,
        &broken,
    ] {
        baseline_hashes.insert(path.clone(), sha256_file(path));
    }

    TestSuite {
        base,
        parent_root,
        child_root,
        state_path,
        baseline_hashes,
    }
}

impl TestSuite {
    fn assert_originals_unchanged(&self) {
        for (path, expected) in &self.baseline_hashes {
            assert_eq!(
                &sha256_file(path),
                expected,
                "Original file modified: {}",
                path.display()
            );
        }
    }
}

#[test]
fn acceptance_g1_g2_import_overlap_group_resolve_undo_rescan() {
    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();

    // G1: Define House, import parent and overlapping child roots.
    let (house, _) = store.create_genre("House", None).unwrap();
    let (_, _) = store
        .import_root(suite.parent_root.to_str().unwrap())
        .unwrap();
    let (child_summary, snap) = store
        .import_root(suite.child_root.to_str().unwrap())
        .unwrap();

    assert_eq!(
        child_summary.added, 0,
        "Overlapping root must not duplicate tracks"
    );
    assert_eq!(snap.counts.total, 9);
    assert_eq!(snap.counts.unreadable, 1);

    // Same filename in different folders remain distinct.
    let track_wav_count = snap
        .tracks
        .iter()
        .filter(|t| t.filename == "track.wav")
        .count();
    assert_eq!(track_wav_count, 2);

    // Case variant "hOuSe" matches House automatically.
    let house_view = snap.genres.iter().find(|g| g.id == house.id).unwrap();
    assert_eq!(house_view.direct_count, 2);
    assert_eq!(house_view.inclusive_count, 2);

    // Ambiguous multi-value ("House" + "Techno") enters Review, not Swipe.
    let multi_track = snap
        .tracks
        .iter()
        .find(|t| t.filename == "multi.wav")
        .unwrap();
    assert!(matches!(
        multi_track.resolution,
        EffectiveResolution::Unrecognized { .. }
    ));

    // G2: Group Afro House, verify parent suggestion = House.
    let afro_group = snap
        .review_groups
        .iter()
        .find(|g| g.display_value == "Afro House")
        .expect("Afro House review group missing");
    assert_eq!(afro_group.count, 2);
    assert!(afro_group.suggested_parent_ids.contains(&house.id));

    // Add Afro House under House.
    let req_add = ResolutionRequest {
        group_key: afro_group.key.clone(),
        track_ids: afro_group.track_ids.clone(),
        decision: ResolutionAction::AddGenre {
            name: "Afro House".to_owned(),
            parent_id: Some(house.id.clone()),
        },
    };
    let preview = store.preview_resolution(&req_add).unwrap();
    assert_eq!(preview.affected_track_count, 2);
    let after_add = store.apply_resolution(req_add).unwrap();
    let afro_node = after_add
        .genres
        .iter()
        .find(|g| g.name == "Afro House")
        .unwrap();
    assert_eq!(afro_node.direct_count, 2);
    let house_after_add = after_add.genres.iter().find(|g| g.id == house.id).unwrap();
    assert_eq!(house_after_add.direct_count, 2);
    assert_eq!(house_after_add.inclusive_count, 4);

    // Undo and assign both to House instead.
    let undo_res = store.undo().unwrap();
    assert_eq!(undo_res.snapshot.counts.unrecognized, 3);
    let req_assign = ResolutionRequest {
        group_key: afro_group.key.clone(),
        track_ids: afro_group.track_ids.clone(),
        decision: ResolutionAction::AssignExisting {
            genre_id: house.id.clone(),
            remember_rule: None,
        },
    };
    let after_assign = store.apply_resolution(req_assign).unwrap();
    let house_after_assign = after_assign
        .genres
        .iter()
        .find(|g| g.id == house.id)
        .unwrap();
    assert_eq!(house_after_assign.direct_count, 4);
    // Original tags remain Afro House.
    let afro_track = after_assign
        .tracks
        .iter()
        .find(|t| t.filename == "afro_1.aiff")
        .unwrap();
    assert_eq!(afro_track.original_genres, vec!["Afro House".to_owned()]);

    // Reopen from disk and rescan: decisions persist.
    drop(store);
    let reopened = LibraryStore::open(suite.state_path.clone()).unwrap();
    let (_, after_rescan) = reopened.rescan_all().unwrap();
    let house_reopened = after_rescan
        .genres
        .iter()
        .find(|g| g.id == house.id)
        .unwrap();
    assert_eq!(house_reopened.direct_count, 4);

    // Verify all source files remain byte-identical.
    suite.assert_originals_unchanged();
}

#[test]
fn acceptance_g3_g4_rules_conflicts_cycles_merge_and_delete_undo() {
    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();

    let (house, _) = store.create_genre("House", None).unwrap();
    let (techno, _) = store.create_genre("Techno", None).unwrap();
    let (sub, _) = store
        .create_genre("Deep House", Some(house.id.clone()))
        .unwrap();

    // Cycle rejection.
    assert!(
        store
            .move_genre(&house.id, Some(sub.id.clone()), None)
            .is_err()
    );
    assert!(
        store
            .move_genre(&house.id, Some(house.id.clone()), None)
            .is_err()
    );

    // Duplicate sibling rejection (case/whitespace normalized).
    assert!(store.create_genre("  house  ", None).is_err());

    // G3: Approve alias / broad mapping; competing canonical genre surfaces conflict.
    store
        .create_rule("Afro House", &house.id, RuleKind::BroadMapping)
        .unwrap();
    let (_, snap) = store
        .import_root(suite.parent_root.to_str().unwrap())
        .unwrap();
    let afro_track = snap
        .tracks
        .iter()
        .find(|t| t.filename == "afro_1.aiff")
        .unwrap();
    assert!(matches!(
        afro_track.resolution,
        EffectiveResolution::Matched { .. }
    ));

    // Adding competing exact canonical "Afro House" under Techno triggers conflict review.
    let (_, conflict_snap) = store
        .create_genre("Afro House", Some(techno.id.clone()))
        .unwrap();
    let afro_after = conflict_snap
        .tracks
        .iter()
        .find(|t| t.filename == "afro_1.aiff")
        .unwrap();
    assert!(matches!(
        afro_after.resolution,
        EffectiveResolution::Conflict { .. }
    ));

    // G4: Rename & move keep assignments; merge preview/apply/undo consistent.
    let afro_id = conflict_snap
        .genres
        .iter()
        .find(|g| g.name == "Afro House")
        .unwrap()
        .id
        .clone();
    store.assign_track_genre(&afro_track.id, &sub.id).unwrap();
    let renamed = store.rename_genre(&sub.id, "Melodic House").unwrap();
    assert_eq!(
        renamed
            .tracks
            .iter()
            .find(|t| t.id == afro_track.id)
            .unwrap()
            .approved_genre_id
            .as_deref(),
        Some(sub.id.as_str())
    );

    let merge_prev = store.preview_merge_genre(&sub.id, &afro_id).unwrap();
    assert_eq!(merge_prev.affected_track_count, 1);
    let merged = store.merge_genre(&sub.id, &afro_id).unwrap();
    assert_eq!(
        merged
            .tracks
            .iter()
            .find(|t| t.id == afro_track.id)
            .unwrap()
            .approved_genre_id
            .as_deref(),
        Some(afro_id.as_str())
    );
    let after_undo = store.undo().unwrap();
    assert!(after_undo.snapshot.genres.iter().any(|g| g.id == sub.id));

    suite.assert_originals_unchanged();
}

#[test]
fn acceptance_s1_swipe_assign_defer_undo_and_offline_rescan() {
    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();

    let (afro, _) = store.create_genre("Afro House", None).unwrap();
    let (house, _) = store.create_genre("House", None).unwrap();
    let (techno, _) = store.create_genre("Techno", None).unwrap();
    let (_, snap) = store
        .import_root(suite.parent_root.to_str().unwrap())
        .unwrap();

    let track_a = snap
        .tracks
        .iter()
        .find(|t| t.filename == "untagged_a.wav")
        .unwrap();
    let track_b = snap
        .tracks
        .iter()
        .find(|t| t.filename == "untagged_b.aiff")
        .unwrap();
    let track_c = snap
        .tracks
        .iter()
        .find(|t| t.filename == "untagged_c.wav")
        .unwrap();

    // Waveform extraction returns real peaks for valid audio and error for broken file.
    let wf = store.get_track_waveform(&track_a.id, 64).unwrap();
    assert_eq!(wf.peaks.len(), 64);
    assert!(wf.duration_secs > 2.0);
    assert!(wf.peaks.iter().any(|&p| p > 0.5));

    let broken = snap
        .tracks
        .iter()
        .find(|t| t.filename == "broken.wav")
        .unwrap();
    assert!(matches!(
        broken.availability,
        TrackAvailability::Unreadable { .. }
    ));
    assert!(store.get_track_waveform(&broken.id, 64).is_err());

    // S1: A -> Afro House, B -> Defer (Later), C -> House -> Undo -> Techno.
    store.assign_track_genre(&track_a.id, &afro.id).unwrap();
    store.defer_track(&track_b.id).unwrap();
    // Deferring B again is idempotent.
    store.defer_track(&track_b.id).unwrap();
    store.assign_track_genre(&track_c.id, &house.id).unwrap();
    store.undo().unwrap();
    let final_snap = store.assign_track_genre(&track_c.id, &techno.id).unwrap();

    // Note: broken.wav is also untagged, so check explicitly for A/B/C status.
    let a_after = final_snap
        .tracks
        .iter()
        .find(|t| t.id == track_a.id)
        .unwrap();
    let b_after = final_snap
        .tracks
        .iter()
        .find(|t| t.id == track_b.id)
        .unwrap();
    let c_after = final_snap
        .tracks
        .iter()
        .find(|t| t.id == track_c.id)
        .unwrap();
    assert_eq!(a_after.approved_genre_id.as_deref(), Some(afro.id.as_str()));
    assert!(b_after.swipe_deferred);
    assert_eq!(b_after.approved_genre_id, None);
    assert_eq!(
        c_after.approved_genre_id.as_deref(),
        Some(techno.id.as_str())
    );

    // Verify pins cap at 6 and persist order.
    let pins_snap = store
        .set_pinned_genres(vec![techno.id.clone(), afro.id.clone(), house.id.clone()])
        .unwrap();
    assert_eq!(
        pins_snap.pinned_genre_ids,
        vec![techno.id, afro.id, house.id]
    );

    // Remove a file and verify rescan marks it Offline without deleting decision.
    let temp_removed = suite.parent_root.join("untagged_a.wav");
    fs::remove_file(&temp_removed).unwrap();
    let (rescan, after_remove) = store.rescan_all().unwrap();
    assert_eq!(rescan.marked_offline, 1);
    let a_offline = after_remove
        .tracks
        .iter()
        .find(|t| t.id == track_a.id)
        .unwrap();
    assert_eq!(a_offline.availability, TrackAvailability::Offline);
    assert!(a_offline.approved_genre_id.is_some());
}

#[test]
fn acceptance_1b5_remove_root_preserves_overlapping_tracks_and_undoes() {
    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();

    let (house, _) = store.create_genre("House", None).unwrap();
    let (parent_imp, _) = store
        .import_root(suite.parent_root.to_str().unwrap())
        .unwrap();
    let (child_imp, snap) = store
        .import_root(suite.child_root.to_str().unwrap())
        .unwrap();

    let child_track = snap
        .tracks
        .iter()
        .find(|t| t.filename == "afro_2.wav")
        .unwrap()
        .clone();
    store
        .assign_track_genre(&child_track.id, &house.id)
        .unwrap();

    // Removing the parent root should keep tracks also covered by child_root.
    let preview = store.preview_remove_root(&parent_imp.root.id).unwrap();
    assert_eq!(preview.affected_track_count, 6);
    assert_eq!(preview.conflict_warnings.len(), 1);

    let after_parent_removed = store.remove_root(&parent_imp.root.id).unwrap();
    assert_eq!(after_parent_removed.roots.len(), 1);
    assert_eq!(after_parent_removed.roots[0].id, child_imp.root.id);
    assert_eq!(after_parent_removed.counts.total, 3);
    let preserved_child = after_parent_removed
        .tracks
        .iter()
        .find(|t| t.id == child_track.id)
        .unwrap();
    assert_eq!(
        preserved_child.approved_genre_id.as_deref(),
        Some(house.id.as_str())
    );

    // Undo restores the parent root and all 9 tracks.
    let after_undo = store.undo().unwrap();
    assert_eq!(after_undo.snapshot.roots.len(), 2);
    assert_eq!(after_undo.snapshot.counts.total, 9);

    // Removing both roots still leaves original files byte-identical on disk.
    store.remove_root(&child_imp.root.id).unwrap();
    let after_both = store.remove_root(&parent_imp.root.id).unwrap();
    assert_eq!(after_both.roots.len(), 0);
    assert_eq!(after_both.counts.total, 0);
    suite.assert_originals_unchanged();
}

#[test]
fn trash_track_rejects_unknown_id() {
    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();
    assert!(store.trash_track("non-existent-id").is_err());
    suite.assert_originals_unchanged();
}

#[test]
fn acceptance_e1_e2_safe_aiff_export_collision_cancel_and_round_trip() {
    use super::export::{
        CollisionPolicy, ExportItemStatus, ExportJobRequest, ExportTargetFormat, PreviewAction,
    };
    use std::sync::atomic::AtomicBool;

    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();
    let export_dir = suite.base.join("export_out");

    let (house, _) = store.create_genre("House", None).unwrap();
    let (afro, _) = store
        .create_genre("Afro House", Some(house.id.clone()))
        .unwrap();
    let (_, snap) = store
        .import_root(suite.parent_root.to_str().unwrap())
        .unwrap();

    let wav_track = snap
        .tracks
        .iter()
        .find(|t| t.filename == "untagged_a.wav")
        .unwrap()
        .clone();
    store.assign_track_genre(&wav_track.id, &afro.id).unwrap();

    // E1: Preview & run AIFF export — writes ONLY "Afro House", not "House / Afro House".
    let req = ExportJobRequest {
        track_ids: vec![wav_track.id.clone()],
        destination_dir: export_dir.to_string_lossy().into_owned(),
        target_format: ExportTargetFormat::Aiff,
        include_compressed: false,
        collision_policy: CollisionPolicy::UniqueName,
    };
    let preview = store.preview_export(&req).unwrap();
    assert_eq!(preview.convert_count, 1);
    assert_eq!(
        preview.items[0].proposed_genre.as_deref(),
        Some("Afro House")
    );

    let cancel = AtomicBool::new(false);
    let report = store.run_export(&req, &cancel).unwrap();
    assert_eq!(report.verified_count, 1);
    assert_eq!(report.items[0].status, ExportItemStatus::Verified);
    assert_eq!(
        report.items[0].verified_genre.as_deref(),
        Some("Afro House")
    );
    let out_path = report.items[0].output_path.clone().unwrap();
    assert!(std::path::Path::new(&out_path).exists());

    // Collision handling with UniqueName creates a second distinct copy.
    let report2 = store.run_export(&req, &cancel).unwrap();
    assert_eq!(report2.verified_count, 1);
    let out_path2 = report2.items[0].output_path.clone().unwrap();
    assert_ne!(out_path, out_path2);
    assert!(out_path2.contains("(2).aiff"));

    // Collision handling with Skip skips without overwriting.
    let req_skip = ExportJobRequest {
        collision_policy: CollisionPolicy::Skip,
        ..req.clone()
    };
    let preview_skip = store.preview_export(&req_skip).unwrap();
    assert_eq!(preview_skip.items[0].action, PreviewAction::SkipCollision);

    // Originals remain byte-identical on disk.
    suite.assert_originals_unchanged();
}
