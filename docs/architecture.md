# Architecture

Gordium is an offline Tauri 2 desktop application for organizing DJ music libraries without modifying source audio files. It uses a thin Svelte 5 frontend, typed feature APIs, and authoritative Rust domain and audio services.

## Data Flow

```text
Svelte views (LibraryView / GenreManagerView / SwipeView / WaveformPlayer)
  -> src/lib/features/workspace/api/workspace.ts (typed invoke & dialog wrappers)
  -> @tauri-apps/api/core invoke(...) & @tauri-apps/plugin-dialog open(...)
  -> src-tauri/src/lib.rs (commands + gordium-audio:// URI protocol + managed LibraryStore)
  -> src-tauri/src/commands/{workspace,genres,swipe,audio}.rs
  -> src-tauri/src/domain/{model,resolution,audio,store}.rs
```

## Boundaries

- **UI (`src/App.svelte`, `src/lib/features/*/components/`)**: Presentation, keyboard shortcuts, local filters, session state, and gesture-protected playback controls. Direct imports of `@tauri-apps/api` and `@tauri-apps/api/*` in `.svelte` files are blocked by ESLint `no-restricted-imports`.
- **Feature API (`src/lib/features/workspace/api/workspace.ts`)**: Owns command names, payload construction, audio stream URL formatting, and folder picker invocation.
- **Rust Domain (`src-tauri/src/domain/`)**:
  - `model.rs`: Serializable state, resolution enums, review groups, impact previews, waveform data, and undo results.
  - `resolution.rs`: Normalized matching (case + redundant whitespace only), conflict detection, word-token parent suggestions, direct vs inclusive genre counts, and full-path collision detection.
  - `audio.rs`: Read-only metadata/tag/artwork extraction via `lofty`, real decodability probing and normalized PCM waveform peak extraction via `symphonia`.
  - `store.rs`: Thread-safe `LibraryStore` with atomic persistence (temp write + rename to `<app_data_dir>/gordium-state.json`), overlap deduplication by canonical path, undo history preserving newly created genres still referenced by later state, and strict read-only handling of originals.

## Audio Streaming

- `gordium-audio` custom URI scheme registered in `src-tauri/src/lib.rs` serves **only** registered `canonical_path` entries read-only by `track_id`.
- Supports HTTP `Range` requests (`206 Partial Content`, `Accept-Ranges: bytes`) for responsive seeking in WKWebView/WebView2.
- If waveform decoding fails, `WaveformPlayer.svelte` falls back to a truthful playback progress bar instead of drawing fake bars.

## Effective Genre Precedence

1. Approved per-track choice (`approved_genre_id`)
2. Unambiguous match against canonical genres (normalized exact), spelling alias, or broad mapping rule
3. Empty tags -> `Missing` (`Fresh` if not deferred, `Later` if deferred)
4. Non-empty unrecognized or conflicting tags -> `Review queue` (grouped by incoming value)

## Security

- `withGlobalTauri: false` in `src-tauri/tauri.conf.json`.
- `src-tauri/capabilities/default.json` grants only `core:default` and `dialog:allow-open` scoped to the `main` window.
- Production CSP restricts scripts, styles, fonts, images (`'self'`, `data:`, `blob:`), media (`'self'`, `gordium-audio:`, `http://gordium-audio.localhost`), and IPC (`ipc:`, `http://ipc.localhost`).
- `tauri-plugin-mcp-bridge` is registered strictly behind `#[cfg(debug_assertions)]` for local dev inspection.
- No network requests during import and no writes to source audio files.
