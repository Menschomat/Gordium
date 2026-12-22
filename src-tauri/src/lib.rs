mod commands;
mod domain;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use tauri::Manager;

use crate::domain::store::LibraryStore;
use crate::domain::stream_server::AudioStreamServer;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());

    #[cfg(all(debug_assertions, feature = "mcp-bridge"))]
    let builder = builder.plugin(tauri_plugin_mcp_bridge::init());

    builder
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
            let state_path = data_dir.join("gordium.db");
            let store = Arc::new(LibraryStore::open(state_path)?);
            let stream_server = AudioStreamServer::start(Arc::clone(&store))?;
            let convert_cancel =
                commands::convert::ConvertCancelFlag(Arc::new(AtomicBool::new(false)));
            let mb_cancel = commands::metadata::MbCancelFlag(Arc::new(AtomicBool::new(false)));
            let loudness_cancel =
                commands::loudness::LoudnessCancelFlag(Arc::new(AtomicBool::new(false)));
            app.manage(store);
            app.manage(stream_server);
            app.manage(convert_cancel);
            app.manage(mb_cancel);
            app.manage(loudness_cancel);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::workspace::get_workspace_snapshot,
            commands::workspace::import_folder,
            commands::workspace::preview_remove_root,
            commands::workspace::remove_root,
            commands::workspace::rescan_library,
            commands::workspace::retry_track_availability,
            commands::workspace::undo_last_action,
            commands::genres::seed_example_genres,
            commands::genres::create_genre,
            commands::genres::rename_genre,
            commands::genres::move_genre,
            commands::genres::preview_merge_genre,
            commands::genres::merge_genre,
            commands::genres::preview_delete_genre,
            commands::genres::delete_genre,
            commands::genres::preview_resolution,
            commands::genres::apply_resolution,
            commands::genres::create_rule,
            commands::genres::update_rule,
            commands::genres::delete_rule,
            commands::swipe::assign_track_genre,
            commands::swipe::defer_track,
            commands::swipe::trash_track,
            commands::swipe::set_pinned_genres,
            commands::audio::get_track_waveform,
            commands::audio::get_audio_stream_url,
            commands::audio::get_artwork_base_url,
            commands::convert::preview_convert_tracks,
            commands::convert::convert_tracks_in_place,
            commands::convert::cancel_conversion,
            commands::metadata::suggest_track_metadata,
            commands::metadata::update_track_metadata,
            commands::metadata::add_track_source_link,
            commands::metadata::remove_track_source_link,
            commands::metadata::lookup_musicbrainz_track,
            commands::metadata::batch_lookup_musicbrainz,
            commands::metadata::cancel_musicbrainz_lookup,
            commands::metadata::batch_apply_musicbrainz,
            commands::metadata::open_external_url,
            commands::metadata::sync_track_from_soundcloud,
            commands::players::get_player_profiles,
            commands::players::evaluate_player_compatibility,
            commands::players::record_playback_report,
            commands::rekordbox::update_rekordbox_settings,
            commands::rekordbox::scan_rekordbox_diff,
            commands::rekordbox::apply_rekordbox_pull,
            commands::rekordbox::export_rekordbox_xml,
            commands::loudness::update_loudness_settings,
            commands::loudness::analyze_track_loudness,
            commands::loudness::cancel_loudness_analysis,
            commands::loudness::apply_replaygain_tags,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
