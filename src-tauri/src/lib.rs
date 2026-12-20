mod commands;
mod domain;

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use tauri::Manager;
use tauri::http::{Response, StatusCode, header};

use crate::domain::audio::content_type_for_path;
use crate::domain::store::LibraryStore;

fn parse_range_header(header_val: &str, total_len: u64) -> Option<(u64, u64)> {
    let spec = header_val.strip_prefix("bytes=")?;
    let (start_str, end_str) = spec.split_once('-')?;
    if total_len == 0 {
        return None;
    }
    if start_str.is_empty() {
        let suffix: u64 = end_str.parse().ok()?;
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }
    let start: u64 = start_str.parse().ok()?;
    if start >= total_len {
        return None;
    }
    let end = if end_str.is_empty() {
        total_len - 1
    } else {
        end_str.parse::<u64>().ok()?.min(total_len - 1)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

fn empty_response(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(Vec::new())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());

    #[cfg(debug_assertions)]
    let builder = builder.plugin(tauri_plugin_mcp_bridge::init());

    builder
        .register_uri_scheme_protocol("gordium-audio", |ctx, request| {
            let track_id = request.uri().path().trim_matches('/').to_owned();
            if track_id.is_empty() {
                return empty_response(StatusCode::BAD_REQUEST);
            }
            let store = ctx.app_handle().state::<LibraryStore>();
            let Ok(path) = store.get_track_path(&track_id) else {
                return empty_response(StatusCode::NOT_FOUND);
            };
            let Ok(mut file) = File::open(&path) else {
                return empty_response(StatusCode::NOT_FOUND);
            };
            let Ok(meta) = file.metadata() else {
                return empty_response(StatusCode::INTERNAL_SERVER_ERROR);
            };
            let total_len = meta.len();
            let content_type = content_type_for_path(&path);

            if let Some(range_header) = request
                .headers()
                .get(header::RANGE)
                .and_then(|v| v.to_str().ok())
            {
                if let Some((start, end)) = parse_range_header(range_header, total_len) {
                    let chunk_len = (end - start + 1) as usize;
                    let mut buf = vec![0u8; chunk_len];
                    if file.seek(SeekFrom::Start(start)).is_err()
                        || file.read_exact(&mut buf).is_err()
                    {
                        return empty_response(StatusCode::INTERNAL_SERVER_ERROR);
                    }
                    return Response::builder()
                        .status(StatusCode::PARTIAL_CONTENT)
                        .header(header::CONTENT_TYPE, content_type)
                        .header(header::ACCEPT_RANGES, "bytes")
                        .header(
                            header::CONTENT_RANGE,
                            format!("bytes {start}-{end}/{total_len}"),
                        )
                        .header(header::CONTENT_LENGTH, chunk_len.to_string())
                        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                        .body(buf)
                        .unwrap_or_else(|_| empty_response(StatusCode::INTERNAL_SERVER_ERROR));
                }
                return empty_response(StatusCode::RANGE_NOT_SATISFIABLE);
            }

            let mut buf = Vec::with_capacity(total_len as usize);
            if file.read_to_end(&mut buf).is_err() {
                return empty_response(StatusCode::INTERNAL_SERVER_ERROR);
            }
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, content_type)
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::CONTENT_LENGTH, total_len.to_string())
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .body(buf)
                .unwrap_or_else(|_| empty_response(StatusCode::INTERNAL_SERVER_ERROR))
        })
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
            let state_path = data_dir.join("gordium-state.json");
            let store = LibraryStore::open(state_path)?;
            app.manage(store);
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
            commands::swipe::set_pinned_genres,
            commands::audio::get_track_waveform,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
