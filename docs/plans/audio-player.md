# Unified Audio Player Implementation Plan

## Objective

Implement a persistent, unified audio player engine (`src/lib/features/player/`) shared by both the Library/app-wide docked `PlayerBar` and `Genre Swipe` (`WaveformPlayer`), backed by a single `<audio>` element mounted in `src/App.svelte`.

## Architectural Decisions

- **Single `<audio>` element in `src/App.svelte`**: Prevents overlapping playback across views and keeps audio state centralized.
- **Dual-mode reactive engine (`mode: 'full' | 'excerpt'`)**: Built with Svelte 5 runes (`$state`, `$derived`) in `src/lib/features/player/state/player.svelte.ts`. No external state library.
  - `'full'` mode serves the docked `PlayerBar` with queue navigation (`next`/`previous`), `repeatMode` (`'off' | 'all' | 'one'`), and `localStorage`-persisted volume/mute.
  - `'excerpt'` mode serves `Genre Swipe` with 20-second excerpt playback, section jumping, replay, and auto-stop at `excerptEnd`.
- **Shared `WaveformScrubber` primitive**: `src/lib/ui/WaveformScrubber.svelte` unifies pointer-capture scrubbing, keyboard seeking, and truthful progress-bar fallback across both `PlayerBar` (compact) and `WaveformPlayer` (full height).
- **Zero new Rust or npm dependencies**: Reuses the existing loopback HTTP Range server (`AudioStreamServer`), `get_audio_stream_url`, and `get_track_waveform` via `$lib/features/workspace/api/workspace`.

## Step-by-Step Checklist

- [x] **Step 0: Write Plan Document** — `docs/plans/audio-player.md`
  - Commit: `docs(plan): add unified audio player implementation plan`
- [x] **Step 1: Extract Shared `WaveformScrubber` Primitive**
  - Create `src/lib/ui/WaveformScrubber.svelte` (compact & full height, accessible slider, pointer-capture scrubbing, keyboard seek, truthful fallback).
  - Refactor `src/lib/features/swipe/components/WaveformPlayer.svelte` to use `WaveformScrubber`.
  - Commit: `refactor(ui): extract shared WaveformScrubber component`
- [x] **Step 2: Build Unified Audio Player Engine + Unit Tests**
  - Create `src/lib/features/player/state/player.svelte.ts` (`createAudioPlayer()`).
  - Create `src/lib/features/player/state/player.test.ts`.
  - Commit: `feat(player): add unified reactive audio player engine`
- [x] **Step 3: Refactor `WaveformPlayer.svelte` & `SwipeView.svelte` onto the Shared Engine**
  - Remove duplicate `<audio>` element, IPC calls, and state from `WaveformPlayer.svelte`.
  - Pass shared `player` from `SwipeView.svelte` (with local fallback for isolated tests) and pause excerpt playback on leaving Swipe.
  - Commit: `refactor(swipe): route Swipe playback through unified audio player`
- [x] **Step 4: Build `PlayerBar.svelte` & Wire Single `<audio>` in `App.svelte`**
  - Create `src/lib/features/player/components/PlayerBar.svelte` and `PlayerBar.test.ts`.
  - Mount the single `<audio>` element and `<PlayerBar />` in `src/App.svelte`, reconcile snapshot changes, add reveal handler, and wire global shortcuts (`Space`, `Shift+ArrowLeft`/`Shift+ArrowRight`, `M`).
  - Commit: `feat(player): add persistent PlayerBar and app-level audio host`
- [x] **Step 5: Add Playback Triggers in `LibraryView`, `TrackTable`, and `TrackInspector`**
  - Add table cover-art play/pause overlay, row double-click playback, playing-row highlight, and inspector Play/Pause button.
  - Update `src/lib/features/library/components/LibraryView.test.ts`.
  - Commit: `feat(library): add track playback triggers in table and inspector`
- [x] **Step 6: Update Documentation, Plan Status & Full Verification**
  - Update `docs/architecture.md` and mark this plan complete.
  - Run `pnpm verify`.
  - Commit: `docs(player): update architecture and mark player plan complete`

## Verification

- After each step: `pnpm check && pnpm test && pnpm lint`
- Final gate: `pnpm verify` (formatting, ESLint `--max-warnings 0`, `svelte-check`, `tsc`, Cargo `check`/`clippy`/`test`, Vitest, Vite build)

## Status

Completed — all steps implemented and verified with `pnpm verify`. Manual desktop smoke testing in `pnpm tauri dev` (MP3/AIFF/FLAC/WAV playback, scrubbing, tab switching, and Swipe handoff) remains to be performed by the user.
