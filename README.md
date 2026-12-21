# Gordium

Desktop DJ music-library untangler for genres, ID3 tags, MusicBrainz matching, AIFF conversion, and CDJ/XDJ compatibility checks.

Built with **Tauri 2**, **Rust**, **Svelte 5** (runes), strict **TypeScript**, **Vite**, and **Tailwind CSS v4**. Offline-first by design — the only network request the app makes is an optional user-triggered lookup against the free official MusicBrainz WS/2 API.

## Features

- **Genre Manager**
  - Organize your own genre taxonomy with drag-and-drop reparenting, rename, move, merge, and remove actions.
  - Group unrecognized or conflicting genre tags from imported libraries and resolve them into new subgenres or existing categories, with optional future mapping rules (spelling aliases or broad mappings).
  - Preview every change's track impact before applying; approved genre edits update embedded standard tags in place and support Undo.
- **Genre Swipe**
  - Rapidly triage untagged tracks using real waveform audio excerpts served from a local loopback Range HTTP server.
  - Stable pinned genre buttons, searchable genre picker, keyboard shortcuts, drag-to-defer (_Later_), Undo, and Move to Trash with warning confirmation.
- **Library Explorer & Inspector**
  - Three-pane explorer with collapsible genre and folder trees, sortable multi-select track table, embedded cover art previews, and stream metadata inspection (container, codec, sample rate, bit depth, bitrate, channels, extension mismatch detection).
  - **Non-ID3 format locking & in-place AIFF conversion**: formats without standard ID3 support (such as WAV) are locked from tag writes while showing any non-standard tags read-only, and can be transcoded to AIFF with metadata preservation and verification.
  - **Metadata Workbench & Mass Matching**: offline filename parsing, custom `http(s)` source links, and optional MusicBrainz lookup (single-track and batch) with transparent confidence scoring (`High` / `Medium` / `Low`). Only `High`-confidence matches are pre-selected by default.
- **DJ Player Compatibility**
  - Built-in profiles for **XDJ-700**, **XDJ-1000MK2**, **CDJ-2000NXS2**, and **CDJ-3000** (selectable in Settings).
  - Highlights incompatible and needs-review tracks directly in the library table and logs real hardware deck observations per track.

## Prerequisites

- **Node.js**: Version pinned in `.node-version`
- **pnpm**: Version pinned via `packageManager` in `package.json`
- **Rust**: Toolchain and components pinned in `rust-toolchain.toml` (`rustfmt`, `clippy`)
- **Platform prerequisites**: See the official [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for macOS, Windows, and Linux system packages.

On Ubuntu/Debian Linux, Tauri 2 requires:

```bash
sudo apt-get install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

## Install

```bash
pnpm install
```

## Development

- `pnpm dev`: Starts the Vite dev server on `http://localhost:1420` for frontend iteration. Tauri IPC commands are **not** available in a plain browser.
- `pnpm tauri dev`: Starts the Vite dev server and launches the native desktop window with real Rust IPC commands.
- Optional dev-only MCP bridge: `pnpm tauri dev -- --features mcp-bridge` (compiled out of release builds).

## Checks

Run the full verification suite before submitting changes:

```bash
pnpm verify
```

`pnpm verify` executes formatting checks (`prettier` and `cargo fmt --check`), ESLint (`--max-warnings 0`), TypeScript and Svelte checks (`svelte-check` and `tsc`), Rust `check` and `clippy -D warnings`, frontend and Rust tests, and the Vite production build.

Individual scripts are defined in `package.json`, including `pnpm format`, `pnpm lint`, `pnpm check`, `pnpm test`, `pnpm test:all`, `pnpm rust:check`, `pnpm rust:lint`, and `pnpm rust:test`.

## Production Build

Build the native desktop binary without bundling installers or signing:

```bash
pnpm tauri build --no-bundle
```

On macOS, this outputs `src-tauri/target/release/gordium`.

## Project Structure

- `src/App.svelte`: Application shell, navigation, global shortcuts, and Settings dialog
- `src/lib/ui/`: Shared UI primitives (`Modal.svelte`)
- `src/lib/features/`: Feature modules (`library/`, `genres/`, `swipe/`, `workspace/`) with colocated Vitest tests
- `src-tauri/src/commands/`: Async Tauri IPC command handlers
- `src-tauri/src/domain/`: Rust domain logic (`audio.rs`, `convert.rs`, `metadata.rs`, `musicbrainz.rs`, `players.rs`, `resolution.rs`, `stream_server.rs`, and `store/` submodules)
- `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`: App identity (`cat.local.gordium`), restrictive CSP, and minimal capabilities
- `docs/architecture.md`, `docs/decisions/`: Architecture overview and design decisions
- `.github/workflows/`: CI (`ci.yml`), dependency audit (`audit.yml`), and Dependabot (`dependabot.yml`)

## Troubleshooting

- **Port 1420 already in use**: Vite uses `strictPort: true` to stay aligned with `devUrl` in `src-tauri/tauri.conf.json`. Stop the process occupying port `1420` and retry.
- **Rust toolchain mismatch**: `rust-toolchain.toml` pins the Rust version and components. With `rustup`, missing components are installed automatically.
- **Missing Linux WebKitGTK packages**: Install `libwebkit2gtk-4.1-dev` (Tauri 2 uses WebKitGTK 4.1, not 4.0).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines. Repository engineering conventions live in `AGENTS.md`, `.agent/rules/repository.md`, and `.agents/skills/`.

## License

Gordium is licensed under the GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`). See [LICENSE](LICENSE) for the full text.
