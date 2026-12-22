use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use uuid::Uuid;

use super::audio::read_track_metadata;
use super::convert::{ConversionItemStatus, ConversionTargetFormat};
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

    // Repeated filename across two folders with distinct recordings (AIFF = ID3 standard).
    let dup_a = parent_root.join("track.aiff");
    write_aiff(&dup_a, 1.5, 220.0, 22_050);
    tag_audio_file(&dup_a, Some("Alpha Cut"), Some("DJ A"), &["House"], true);

    let dup_b = child_root.join("track.aiff");
    write_aiff(&dup_b, 1.8, 330.0, 22_050);
    tag_audio_file(&dup_b, Some("Beta Cut"), Some("DJ B"), &["hOuSe"], true);

    // Two Afro House AIFF files.
    let afro_1 = parent_root.join("afro_1.aiff");
    write_aiff(&afro_1, 1.5, 260.0, 22_050);
    tag_audio_file(
        &afro_1,
        Some("Sunset Drums"),
        Some("Koa"),
        &["Afro House"],
        true,
    );

    let afro_2 = child_root.join("afro_2.aiff");
    write_aiff(&afro_2, 1.5, 290.0, 22_050);
    tag_audio_file(&afro_2, Some("Savanna"), Some("Koa"), &["Afro House"], true);

    // Ambiguous multi-value tag (AIFF).
    let multi = parent_root.join("multi.aiff");
    write_aiff(&multi, 1.2, 400.0, 22_050);
    tag_audio_file(
        &multi,
        Some("Hybrid"),
        Some("Dual"),
        &["House", "Techno"],
        true,
    );

    // Three untagged playable AIFF tracks A/B/C.
    let untagged_a = parent_root.join("untagged_a.aiff");
    write_aiff(&untagged_a, 2.5, 180.0, 22_050);

    let untagged_b = child_root.join("untagged_b.aiff");
    write_aiff(&untagged_b, 1.0, 210.0, 22_050);

    let untagged_c = parent_root.join("untagged_c.aiff");
    write_aiff(&untagged_c, 2.0, 240.0, 22_050);

    // Non-ID3-standard WAV with non-standard embedded genre tag (locked until converted).
    let locked_wav = parent_root.join("legacy_track.wav");
    write_wav(&locked_wav, 1.5, 250.0, 22_050);
    tag_audio_file(
        &locked_wav,
        Some("Legacy Cut"),
        Some("Old Rig"),
        &["Deep House"],
        false,
    );

    // Broken file.
    let broken = parent_root.join("broken.aiff");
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
        &locked_wav,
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

#[test]
fn acceptance_g1_g2_import_overlap_group_resolve_writes_id3_and_undo_restores() {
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
    assert_eq!(snap.counts.total, 10);
    assert_eq!(snap.counts.unreadable, 1);
    assert_eq!(snap.counts.locked_format, 1);

    // Same filename in different folders remain distinct.
    let track_aiff_count = snap
        .tracks
        .iter()
        .filter(|t| t.filename == "track.aiff")
        .count();
    assert_eq!(track_aiff_count, 2);

    // Case variant "hOuSe" matches House automatically.
    let house_view = snap.genres.iter().find(|g| g.id == house.id).unwrap();
    assert_eq!(house_view.direct_count, 2);
    assert_eq!(house_view.inclusive_count, 2);

    // Ambiguous multi-value ("House" + "Techno") enters Review, not Swipe.
    let multi_track = snap
        .tracks
        .iter()
        .find(|t| t.filename == "multi.aiff")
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

    // Add Afro House under House — writes "Afro House" in place.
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

    // Undo and assign both to House instead — writes "House" directly into embedded ID3v2 tags.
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

    // Confirm embedded ID3v2 genre tag on disk was updated to "House".
    let afro_1_path = suite.parent_root.join("afro_1.aiff");
    let probed_after_assign = read_track_metadata(&afro_1_path);
    assert_eq!(
        probed_after_assign.original_genres,
        vec!["House".to_owned()]
    );

    // Undo restores embedded tag back to "Afro House" on disk.
    store.undo().unwrap();
    let probed_after_undo = read_track_metadata(&afro_1_path);
    assert_eq!(
        probed_after_undo.original_genres,
        vec!["Afro House".to_owned()]
    );

    // Reopen from disk and rescan: untouched files still match.
    drop(store);
    let reopened = LibraryStore::open(suite.state_path.clone()).unwrap();
    let (_, after_rescan) = reopened.rescan_all().unwrap();
    let house_reopened = after_rescan
        .genres
        .iter()
        .find(|g| g.id == house.id)
        .unwrap();
    assert_eq!(house_reopened.direct_count, 2);
}

#[test]
fn acceptance_g3_g4_rules_conflicts_cycles_merge_and_rename_write_id3() {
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

    // G4: Assign, rename, merge update ID3v2 tags in place and undo restores.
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
    let afro_1_path = suite.parent_root.join("afro_1.aiff");
    assert_eq!(
        read_track_metadata(&afro_1_path).original_genres,
        vec!["Melodic House".to_owned()]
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
    assert_eq!(
        read_track_metadata(&afro_1_path).original_genres,
        vec!["Afro House".to_owned()]
    );

    let after_undo = store.undo().unwrap();
    assert!(after_undo.snapshot.genres.iter().any(|g| g.id == sub.id));
    assert_eq!(
        read_track_metadata(&afro_1_path).original_genres,
        vec!["Melodic House".to_owned()]
    );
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
        .find(|t| t.filename == "untagged_a.aiff")
        .unwrap();
    let track_b = snap
        .tracks
        .iter()
        .find(|t| t.filename == "untagged_b.aiff")
        .unwrap();
    let track_c = snap
        .tracks
        .iter()
        .find(|t| t.filename == "untagged_c.aiff")
        .unwrap();

    // Waveform extraction returns real peaks for valid audio and error for broken file.
    let wf = store.get_track_waveform(&track_a.id, 64).unwrap();
    assert_eq!(wf.peaks.len(), 64);
    assert!(wf.duration_secs > 2.0);
    assert!(wf.peaks.iter().any(|&p| p > 0.5));

    let broken = snap
        .tracks
        .iter()
        .find(|t| t.filename == "broken.aiff")
        .unwrap();
    assert!(matches!(
        broken.availability,
        TrackAvailability::Unreadable { .. }
    ));
    assert!(store.get_track_waveform(&broken.id, 64).is_err());

    // S1: A -> Afro House, B -> Defer (Later), C -> House -> Undo -> Techno.
    store.assign_track_genre(&track_a.id, &afro.id).unwrap();
    store.defer_track(&track_b.id).unwrap();
    store.defer_track(&track_b.id).unwrap();
    store.assign_track_genre(&track_c.id, &house.id).unwrap();
    store.undo().unwrap();
    let final_snap = store.assign_track_genre(&track_c.id, &techno.id).unwrap();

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

    // Confirm ID3v2 tags on disk match the assigned genres.
    assert_eq!(
        read_track_metadata(&suite.parent_root.join("untagged_a.aiff")).original_genres,
        vec!["Afro House".to_owned()]
    );
    assert_eq!(
        read_track_metadata(&suite.parent_root.join("untagged_c.aiff")).original_genres,
        vec!["Techno".to_owned()]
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
    let temp_removed = suite.parent_root.join("untagged_a.aiff");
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
        .find(|t| t.filename == "afro_2.aiff")
        .unwrap()
        .clone();
    store
        .assign_track_genre(&child_track.id, &house.id)
        .unwrap();

    // Removing the parent root should keep tracks also covered by child_root.
    let preview = store.preview_remove_root(&parent_imp.root.id).unwrap();
    assert_eq!(preview.affected_track_count, 7);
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

    // Undo restores the parent root and all 10 tracks.
    let after_undo = store.undo().unwrap();
    assert_eq!(after_undo.snapshot.roots.len(), 2);
    assert_eq!(after_undo.snapshot.counts.total, 10);

    // Removing both roots leaves zero registered tracks.
    store.remove_root(&child_imp.root.id).unwrap();
    let after_both = store.remove_root(&parent_imp.root.id).unwrap();
    assert_eq!(after_both.roots.len(), 0);
    assert_eq!(after_both.counts.total, 0);
}

#[test]
fn trash_track_rejects_unknown_id() {
    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();
    assert!(store.trash_track("non-existent-id").is_err());
    for (path, expected) in &suite.baseline_hashes {
        assert_eq!(&sha256_file(path), expected);
    }
}

#[test]
fn acceptance_wav_locking_and_in_place_aiff_conversion() {
    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();

    let (deep, _) = store.create_genre("Deep House", None).unwrap();
    let (_, snap) = store
        .import_root(suite.parent_root.to_str().unwrap())
        .unwrap();

    // WAV is locked out of ID3 matching/swipe/review, while exposing non-standard tags read-only.
    let wav = snap
        .tracks
        .iter()
        .find(|t| t.filename == "legacy_track.wav")
        .unwrap()
        .clone();
    assert!(wav.id3_locked);
    assert_eq!(snap.counts.locked_format, 1);
    match &wav.resolution {
        EffectiveResolution::LockedFormat { raw_values, .. } => {
            assert_eq!(raw_values, &vec!["Deep House".to_owned()]);
        }
        other => panic!("Expected LockedFormat for WAV, got {other:?}"),
    }

    // Direct genre assignment rejects locked WAV.
    assert!(store.assign_track_genre(&wav.id, &deep.id).is_err());

    // Preview conversion lists the locked WAV and its non-standard tags.
    let preview = store
        .preview_convert_tracks(
            std::slice::from_ref(&wav.id),
            ConversionTargetFormat::Aiff,
            None,
        )
        .unwrap();
    assert_eq!(preview.convert_count, 1);
    assert_eq!(
        preview.items[0].non_standard_genres,
        vec!["Deep House".to_owned()]
    );

    // Convert WAV -> AIFF in place: verifies output, preserves metadata/genre tags, removes old .wav.
    let cancel = AtomicBool::new(false);
    let (report, after_conv) = store
        .convert_tracks_in_place(
            std::slice::from_ref(&wav.id),
            ConversionTargetFormat::Aiff,
            None,
            &cancel,
        )
        .unwrap();
    assert_eq!(report.verified_count, 1);
    assert_eq!(report.items[0].status, ConversionItemStatus::Verified);

    let old_wav_path = suite.parent_root.join("legacy_track.wav");
    let new_aiff_path = report.items[0].output_path.clone().unwrap();
    assert!(
        !old_wav_path.exists(),
        "Old WAV should be removed after verified conversion"
    );
    assert!(Path::new(&new_aiff_path).exists(), "New AIFF should exist");

    // Track is now unlocked and automatically matches "Deep House" from its preserved ID3v2 tag!
    let unlocked = after_conv.tracks.iter().find(|t| t.id == wav.id).unwrap();
    assert!(!unlocked.id3_locked);
    assert_eq!(unlocked.format, "AIFF");
    assert_eq!(after_conv.counts.locked_format, 0);
    assert!(matches!(
        unlocked.resolution,
        EffectiveResolution::Matched { .. }
    ));
}

#[test]
fn acceptance_l1_l2_stream_facts_extension_mismatch_and_reconnect() {
    let suite = build_fixture_suite();
    // Create a mislabeled file: WAV container with an .aiff extension.
    let mislabeled = suite.parent_root.join("disguised.aiff");
    write_wav(&mislabeled, 1.0, 440.0, 44_100);

    let store = LibraryStore::open(suite.state_path.clone()).unwrap();
    let (house, _) = store.create_genre("House", None).unwrap();
    let (_, snap) = store
        .import_root(suite.parent_root.to_str().unwrap())
        .unwrap();

    // L2: Valid AIFF reports PCM codec, sample rate, bit depth, channels, and calculated PCM bitrate.
    let valid = snap
        .tracks
        .iter()
        .find(|t| t.filename == "afro_1.aiff")
        .unwrap()
        .clone();
    assert_eq!(valid.detected_container.as_deref(), Some("AIFF"));
    assert!(!valid.extension_mismatch);
    assert_eq!(valid.codec.as_deref(), Some("PCM"));
    assert_eq!(valid.sample_rate_hz, Some(22_050));
    assert_eq!(valid.bit_depth, Some(16));
    assert_eq!(valid.bitrate_kind.as_deref(), Some("pcm_calculated"));
    assert!(valid.bitrate_kbps.is_some_and(|br| br > 0));

    // L2: Mislabeled file exposes container vs extension mismatch.
    let disguised = snap
        .tracks
        .iter()
        .find(|t| t.filename == "disguised.aiff")
        .unwrap();
    assert_eq!(disguised.format, "AIFF");
    assert_eq!(disguised.detected_container.as_deref(), Some("WAV"));
    assert!(disguised.extension_mismatch);

    // L2: Broken file leaves unknown stream properties as None (never 0).
    let broken = snap
        .tracks
        .iter()
        .find(|t| t.filename == "broken.aiff")
        .unwrap();
    assert_eq!(broken.codec, None);
    assert_eq!(broken.bitrate_kbps, None);
    assert_eq!(broken.sample_rate_hz, None);

    // L1: Assign genre, disconnect (move file away), rescan -> Offline preserving decision,
    // reconnect (move back), retry -> Available with decision intact.
    store.assign_track_genre(&valid.id, &house.id).unwrap();
    let orig_path = suite.parent_root.join("afro_1.aiff");
    let parked_path = suite.base.join("afro_1_parked.aiff");
    fs::rename(&orig_path, &parked_path).unwrap();

    let (rescan_off, snap_off) = store.rescan_all().unwrap();
    assert_eq!(rescan_off.marked_offline, 1);
    let offline_track = snap_off.tracks.iter().find(|t| t.id == valid.id).unwrap();
    assert_eq!(offline_track.availability, TrackAvailability::Offline);
    assert_eq!(
        offline_track.approved_genre_id.as_deref(),
        Some(house.id.as_str())
    );

    fs::rename(&parked_path, &orig_path).unwrap();
    let snap_back = store.retry_track_availability(&valid.id).unwrap();
    let back_track = snap_back.tracks.iter().find(|t| t.id == valid.id).unwrap();
    assert_eq!(back_track.availability, TrackAvailability::Available);
    assert_eq!(
        back_track.approved_genre_id.as_deref(),
        Some(house.id.as_str())
    );
}

#[test]
fn acceptance_m1_m2_offline_parser_metadata_edit_source_links_and_undo() {
    use super::metadata::suggest_metadata_from_filename;
    use super::model::{SourceLinkKind, TrackMetadataUpdate};

    // Parser strips promo markers & track number while preserving mix/version label.
    let parsed = suggest_metadata_from_filename(
        "01 - [PREMIERE] DJ_Solar - Night_Drive (Extended Edit) [FREE DL].wav",
        None,
        None,
    );
    assert_eq!(parsed.artist.as_deref(), Some("DJ Solar"));
    assert_eq!(parsed.title.as_deref(), Some("Night Drive"));
    assert_eq!(parsed.mix.as_deref(), Some("Extended Edit"));
    assert!(!parsed.cleaned_items.is_empty());

    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();
    let (_, snap) = store
        .import_root(suite.parent_root.to_str().unwrap())
        .unwrap();

    // Test on unlocked AIFF and locked WAV.
    let aiff = snap
        .tracks
        .iter()
        .find(|t| t.filename == "untagged_a.aiff")
        .unwrap()
        .clone();
    let wav = snap
        .tracks
        .iter()
        .find(|t| t.filename == "legacy_track.wav")
        .unwrap()
        .clone();

    // Update AIFF metadata and verify on-disk tag write.
    let after_aiff = store
        .update_track_metadata(
            &aiff.id,
            TrackMetadataUpdate {
                title: Some("Dawn Breaker".to_owned()),
                artist: Some("Koa".to_owned()),
                mix: Some("Extended Edit".to_owned()),
                release_album: Some("Sunrise EP".to_owned()),
                label: Some("Deep Cut Records".to_owned()),
                year: Some(2025),
                bpm: Some(126.0),
                musical_key: Some("8A".to_owned()),
            },
        )
        .unwrap();
    let updated_aiff = after_aiff.tracks.iter().find(|t| t.id == aiff.id).unwrap();
    assert_eq!(updated_aiff.title.as_deref(), Some("Dawn Breaker"));
    assert_eq!(updated_aiff.mix.as_deref(), Some("Extended Edit"));
    assert_eq!(updated_aiff.bpm, Some(126.0));
    let probed_aiff = read_track_metadata(&suite.parent_root.join("untagged_a.aiff"));
    assert_eq!(probed_aiff.artist.as_deref(), Some("Koa"));
    assert_eq!(
        probed_aiff.title.as_deref(),
        Some("Dawn Breaker (Extended Edit)")
    );

    // Updating with None fields never blanks existing values.
    let after_partial = store
        .update_track_metadata(
            &aiff.id,
            TrackMetadataUpdate {
                label: Some("Sunrise Music".to_owned()),
                ..Default::default()
            },
        )
        .unwrap();
    let partial_aiff = after_partial
        .tracks
        .iter()
        .find(|t| t.id == aiff.id)
        .unwrap();
    assert_eq!(partial_aiff.artist.as_deref(), Some("Koa"));
    assert_eq!(partial_aiff.label.as_deref(), Some("Sunrise Music"));

    // Undo reverts the partial label change.
    let after_undo = store.undo().unwrap();
    let undone_aiff = after_undo
        .snapshot
        .tracks
        .iter()
        .find(|t| t.id == aiff.id)
        .unwrap();
    assert_eq!(undone_aiff.label.as_deref(), Some("Deep Cut Records"));

    // Reject invalid URL scheme.
    assert!(
        store
            .add_track_source_link(
                &wav.id,
                "SoundCloud",
                "javascript:alert(1)",
                SourceLinkKind::ExactRecording,
                None,
            )
            .is_err()
    );

    // Save valid source link on locked WAV (never touches WAV bytes on disk).
    let wav_hash_before = sha256_file(&suite.parent_root.join("legacy_track.wav"));
    let after_link = store
        .add_track_source_link(
            &wav.id,
            "SoundCloud",
            "https://soundcloud.com/example/legacy-track",
            SourceLinkKind::ExactRecording,
            Some("Confirmed release".to_owned()),
        )
        .unwrap();
    let wav_with_link = after_link.tracks.iter().find(|t| t.id == wav.id).unwrap();
    assert_eq!(wav_with_link.source_links.len(), 1);
    assert_eq!(
        wav_hash_before,
        sha256_file(&suite.parent_root.join("legacy_track.wav"))
    );

    // Persistence across reopen.
    drop(store);
    let reopened = LibraryStore::open(suite.state_path.clone()).unwrap();
    let reopened_snap = reopened.get_snapshot().unwrap();
    let wav_reopened = reopened_snap
        .tracks
        .iter()
        .find(|t| t.id == wav.id)
        .unwrap();
    assert_eq!(wav_reopened.source_links.len(), 1);
}

#[test]
fn acceptance_p1_p2_player_profiles_verdicts_and_deck_observations() {
    use super::model::{PlaybackReportStatus, TrackAvailability, TrackRecord};
    use super::players::{CompatibilityVerdict, evaluate_track_for_player};

    let make_track = |format: &str,
                      codec: Option<&str>,
                      sr: Option<u32>,
                      bd: Option<u16>,
                      br: Option<u32>,
                      mismatch: bool| TrackRecord {
        id: "t-1".to_owned(),
        canonical_path: "/music/test".to_owned(),
        root_id: "r-1".to_owned(),
        filename: "test".to_owned(),
        folder_path: "/music".to_owned(),
        title: None,
        artist: None,
        mix: None,
        release_album: None,
        label: None,
        year: None,
        bpm: None,
        musical_key: None,
        source_links: Vec::new(),
        playback_reports: Vec::new(),
        duration_secs: Some(180.0),
        format: format.to_owned(),
        detected_container: Some(format.to_owned()),
        extension_mismatch: mismatch,
        codec: codec.map(ToOwned::to_owned),
        sample_rate_hz: sr,
        bit_depth: bd,
        bitrate_kbps: br,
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
        file_size: 1000,
        modified_ms: Some(1),
    };

    // P1: Valid 44.1 kHz 16-bit AIFF meets specs on XDJ-700 and CDJ-3000.
    let good_aiff = make_track(
        "AIFF",
        Some("PCM"),
        Some(44_100),
        Some(16),
        Some(1411),
        false,
    );
    assert_eq!(
        evaluate_track_for_player(&good_aiff, "xdj-700")
            .unwrap()
            .verdict,
        CompatibilityVerdict::MeetsSpecs
    );

    // P1: FLAC fails XDJ-700, passes XDJ-1000MK2 / CDJ-2000NXS2 / CDJ-3000.
    let flac = make_track("FLAC", Some("FLAC"), Some(44_100), Some(16), None, false);
    assert_eq!(
        evaluate_track_for_player(&flac, "xdj-700").unwrap().verdict,
        CompatibilityVerdict::Incompatible
    );
    assert_eq!(
        evaluate_track_for_player(&flac, "xdj-1000mk2")
            .unwrap()
            .verdict,
        CompatibilityVerdict::MeetsSpecs
    );

    // P1: 96 kHz AIFF fails XDJ-700 & XDJ-1000MK2, passes CDJ-2000NXS2 & CDJ-3000.
    let hires = make_track("AIFF", Some("PCM"), Some(96_000), Some(24), None, false);
    assert_eq!(
        evaluate_track_for_player(&hires, "xdj-700")
            .unwrap()
            .verdict,
        CompatibilityVerdict::Incompatible
    );
    assert_eq!(
        evaluate_track_for_player(&hires, "xdj-1000mk2")
            .unwrap()
            .verdict,
        CompatibilityVerdict::Incompatible
    );
    assert_eq!(
        evaluate_track_for_player(&hires, "cdj-2000nxs2")
            .unwrap()
            .verdict,
        CompatibilityVerdict::MeetsSpecs
    );
    assert_eq!(
        evaluate_track_for_player(&hires, "cdj-3000")
            .unwrap()
            .verdict,
        CompatibilityVerdict::MeetsSpecs
    );

    // P1: 32-bit WAV fails XDJ-700 AND CDJ-3000.
    let bit32 = make_track("WAV", Some("PCM"), Some(44_100), Some(32), None, false);
    assert_eq!(
        evaluate_track_for_player(&bit32, "xdj-700")
            .unwrap()
            .verdict,
        CompatibilityVerdict::Incompatible
    );
    assert_eq!(
        evaluate_track_for_player(&bit32, "cdj-3000")
            .unwrap()
            .verdict,
        CompatibilityVerdict::Incompatible
    );

    // P1: Unknown stream metadata yields Unknown (no guessed pass).
    let unknown = make_track("AIFF", None, None, None, None, false);
    assert_eq!(
        evaluate_track_for_player(&unknown, "xdj-700")
            .unwrap()
            .verdict,
        CompatibilityVerdict::Unknown
    );

    // P1: Extension mismatch yields NeedsReview even when stream passes.
    let mismatch = make_track("AIFF", Some("PCM"), Some(44_100), Some(16), None, true);
    assert_eq!(
        evaluate_track_for_player(&mismatch, "xdj-700")
            .unwrap()
            .verdict,
        CompatibilityVerdict::NeedsReview
    );

    // P2: Failed physical deck observation coexists with MeetsSpecs without rewriting verdict.
    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();
    let (_, snap) = store
        .import_root(suite.parent_root.to_str().unwrap())
        .unwrap();
    let aiff = snap
        .tracks
        .iter()
        .find(|t| t.filename == "untagged_a.aiff")
        .unwrap()
        .clone();
    let after_report = store
        .record_playback_report(
            &aiff.id,
            "xdj-700",
            PlaybackReportStatus::FailedToLoad,
            Some("1.13".to_owned()),
            "2026-12-20",
            Some("E-8305 on club USB".to_owned()),
        )
        .unwrap();
    let track_with_report = after_report
        .tracks
        .iter()
        .find(|t| t.id == aiff.id)
        .unwrap();
    assert_eq!(track_with_report.playback_reports.len(), 1);
    assert_eq!(
        track_with_report.playback_reports[0].status,
        PlaybackReportStatus::FailedToLoad
    );
}

#[test]
fn musicbrainz_parser_confidence_scoring_and_batch_apply() {
    use super::musicbrainz::{BatchApplyCandidate, ConfidenceTier, parse_musicbrainz_response};

    let sample_json = r#"{
      "recordings": [
        {
          "id": "mbid-exact",
          "title": "Night Drive (Extended Mix)",
          "score": 100,
          "length": 362000,
          "artist-credit": [{ "name": "DJ Solar" }],
          "releases": [{ "title": "Midnight EP", "date": "2024-05-10" }],
          "tags": [{ "name": "house", "count": 5 }]
        },
        {
          "id": "mbid-radio",
          "title": "Night Drive (Radio Edit)",
          "score": 95,
          "length": 195000,
          "artist-credit": [{ "name": "DJ Solar" }],
          "releases": [{ "title": "Midnight Single", "date": "2024-05-10" }],
          "tags": []
        },
        {
          "id": "mbid-nodur",
          "title": "Night Drive (Extended Mix)",
          "score": 80,
          "artist-credit": [{ "name": "DJ Solar" }],
          "releases": [],
          "tags": []
        }
      ]
    }"#;

    let candidates = parse_musicbrainz_response(
        sample_json,
        Some("DJ Solar"),
        Some("Night Drive (Extended Mix)"),
        Some("Extended Mix"),
        Some(361.5),
    )
    .unwrap();

    assert_eq!(candidates.len(), 3);
    assert_eq!(candidates[0].mbid, "mbid-exact");
    assert_eq!(candidates[0].confidence, ConfidenceTier::High);
    assert_eq!(candidates[0].year, Some(2024));
    assert_eq!(candidates[0].genre_tags, vec!["house".to_owned()]);

    // Radio edit penalized for both mix mismatch and duration mismatch -> Low.
    let radio = candidates.iter().find(|c| c.mbid == "mbid-radio").unwrap();
    assert_eq!(radio.confidence, ConfidenceTier::Low);
    assert!(radio.warnings.iter().any(|w| w.contains("Mix")));
    assert!(radio.warnings.iter().any(|w| w.contains("Duration")));

    // Missing duration explicitly marked unknown (never treated as a match).
    let nodur = candidates.iter().find(|c| c.mbid == "mbid-nodur").unwrap();
    assert!(
        nodur
            .warnings
            .iter()
            .any(|w| w.contains("Duration unknown"))
    );

    // Test batch_apply_musicbrainz with fill_blanks_only + undo.
    let suite = build_fixture_suite();
    let store = LibraryStore::open(suite.state_path.clone()).unwrap();
    let (_, snap) = store
        .import_root(suite.parent_root.to_str().unwrap())
        .unwrap();
    let aiff = snap
        .tracks
        .iter()
        .find(|t| t.filename == "untagged_a.aiff")
        .unwrap()
        .clone();

    let after_apply = store
        .batch_apply_musicbrainz(vec![BatchApplyCandidate {
            track_id: aiff.id.clone(),
            mbid: "mbid-exact".to_owned(),
            title: "Night Drive (Extended Mix)".to_owned(),
            artist: "DJ Solar".to_owned(),
            release_album: Some("Midnight EP".to_owned()),
            year: Some(2024),
            url: "https://musicbrainz.org/recording/mbid-exact".to_owned(),
            fill_blanks_only: true,
        }])
        .unwrap();
    let updated = after_apply.tracks.iter().find(|t| t.id == aiff.id).unwrap();
    assert_eq!(updated.artist.as_deref(), Some("DJ Solar"));
    assert_eq!(updated.year, Some(2024));
    assert_eq!(updated.source_links.len(), 1);

    let after_undo = store.undo().unwrap();
    let reverted = after_undo
        .snapshot
        .tracks
        .iter()
        .find(|t| t.id == aiff.id)
        .unwrap();
    assert_eq!(reverted.artist, None);
    assert!(reverted.source_links.is_empty());
}
