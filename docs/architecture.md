# Architecture

Gordium is an offline Tauri 2 desktop application for organizing DJ music libraries. It uses a thin Svelte 5 frontend, typed feature APIs, and authoritative Rust domain and audio services. Gordium edits standard embedded genre tags directly in place and locks non-ID3-standard formats (such as WAV) until converted to a standard format (default AIFF).

## Data Flow

```text
Svelte views (LibraryView + TrackInspector / GenreManagerView / SwipeView / WaveformPlayer / PlayerBar / ConvertFormatModal)
  -> src/lib/features/player/state/player.svelte.ts (unified full & excerpt audio engine, single <audio> element in App.svelte)
  -> src/lib/ui/WaveformScrubber.svelte (shared seekable waveform & progress fallback)
  -> src/lib/features/workspace/api/workspace.ts (typed invoke & dialog wrappers)
  -> @tauri-apps/api/core invoke(...) & @tauri-apps/plugin-dialog open(...)
  -> src-tauri/src/lib.rs (commands + loopback AudioStreamServer + managed LibraryStore)
  -> src-tauri/src/commands/{workspace,genres,swipe,audio,convert}.rs
  -> src-tauri/src/domain/{model,resolution,audio,convert,store,stream_server}.rs
```

## Boundaries

- **UI (`src/App.svelte`, `src/lib/features/*/components/`, `src/lib/ui/`)**: Presentation, keyboard shortcuts, local filters, session state, conversion modal, and gesture-protected playback controls. Shared primitives live in `src/lib/ui/` (`WaveformScrubber.svelte`, `DataTable.svelte`, `VirtualTable.svelte`, `TrackArtwork.svelte`, `ConfirmModal.svelte`, `Badge.svelte`, `Modal.svelte`, `BulkActionBar.svelte`, `TaskProgressBanner.svelte`, `ToastStack.svelte`). Shared test factories (`makeTrack`, `makeGenre`) live in `src/lib/testing/fixtures.ts`. Direct imports of `@tauri-apps/api` and `@tauri-apps/api/*` in `.svelte` files are blocked by ESLint `no-restricted-imports`.
- **Audio Player (`src/lib/features/player/`)**: Single app-level `<audio>` element hosted in `src/App.svelte` and driven by `createAudioPlayer()` (`state/player.svelte.ts`). Supports `'full'` mode (docked `PlayerBar` with queue, repeat, `localStorage`-persisted volume/mute, and snapshot reconciliation) and `'excerpt'` mode (`SwipeView` / `WaveformPlayer` 20-second excerpts with section jumping). Both surfaces share `WaveformScrubber.svelte`.
- **Feature API (`src/lib/features/workspace/api/workspace.ts`)**: Owns command names, payload construction, audio stream URL retrieval, and folder picker invocation.
- **Rust Domain (`src-tauri/src/domain/`)**:
  - `model.rs`: Serializable state, resolution enums (including `LockedFormat`), review groups, impact previews, waveform data, and undo results.
  - `resolution.rs`: Format-locking gate first, then normalized matching (case + redundant whitespace only), conflict detection, word-token parent suggestions, direct vs inclusive genre counts, and full-path collision detection.
  - `audio.rs`: Format classification (`is_id3_standard_format`), metadata/tag/artwork extraction and in-place genre tag writing via `lofty`, real decodability probing and fast seek-sampled waveform peak extraction via `symphonia`.
  - `convert.rs`: Safe in-place conversion (currently WAV → AIFF) via temp file (`.gordium-part-<name>.aiff`), metadata/non-standard tag preservation, independent decodability and duration verification (`±0.5s`), atomic rename, and removal of the old WAV only after verification succeeds.
  - `store.rs`: Thread-safe `LibraryStore` with atomic persistence (`gordium-state.json`), overlap deduplication by canonical path, in-place tag synchronization on assign/resolve/rename/merge/delete/undo, waveform caching, and OS Trash support via `trash`.
  - `stream_server.rs`: Zero-dependency loopback HTTP Range server (`127.0.0.1:0`) with per-launch random UUID token serving registered audio files only.

## Format Policy & Effective Genre Precedence

- Standard tag-capable formats (`MP3`, `AIFF`/`AIF`, `M4A`, `AAC`, `FLAC`) are unlocked and receive approved single genre names directly in place without transcoding.
- Non-ID3-standard formats (`WAV`, unknown) are locked out of matching, Review resolution, and Genre Swipe while still exposing any non-standard embedded tags read-only in Library until converted.

1. Non-ID3-standard format -> `LockedFormat`
2. Approved per-track choice (`approved_genre_id`)
3. Unambiguous match against canonical genres (normalized exact), spelling alias, or broad mapping rule
4. Empty tags -> `Missing` (`Fresh` if not deferred, `Later` if deferred)
5. Non-empty unrecognized or conflicting tags -> `Review queue` (grouped by incoming value)

## Security

- `withGlobalTauri: false` in `src-tauri/tauri.conf.json`.
- `src-tauri/capabilities/default.json` grants only `core:default` and `dialog:allow-open` scoped to the `main` window.
- Production CSP restricts scripts, styles, fonts, images (`'self'`, `data:`, `blob:`), media (`'self'`, `http://127.0.0.1:*`), and IPC (`ipc:`, `http://ipc.localhost`).
- `tauri-plugin-mcp-bridge` is registered strictly behind `#[cfg(debug_assertions)]` for local dev inspection.
- No network requests during import or tagging.
