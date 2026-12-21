# Gordium

Gordium is a minimal offline Tauri 2 desktop application built with Svelte (runes), strict TypeScript, Vite, Tailwind CSS, and Rust.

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

- `pnpm dev`: Starts the Vite dev server on `http://localhost:1420` for fast frontend iteration. Tauri IPC commands are **not** available in a plain browser.
- `pnpm tauri dev`: Starts the Vite dev server and launches the native desktop window with real Rust IPC commands.

## Checks

Run the full verification suite before handoff:

```bash
pnpm verify
```

`pnpm verify` executes formatting checks (`prettier` and `cargo fmt --check`), ESLint (`--max-warnings 0`), TypeScript and Svelte checks (`svelte-check` and `tsc`), Rust `check` and `clippy -D warnings`, frontend and Rust tests, and the Vite production build.

Individual commands are defined in `package.json`, including `pnpm format`, `pnpm lint`, `pnpm check`, `pnpm test`, `pnpm test:all`, `pnpm rust:check`, `pnpm rust:lint`, and `pnpm rust:test`.

## Production Build

Build the native desktop binary without bundling installers or signing:

```bash
pnpm tauri build --no-bundle
```

On macOS, this outputs `src-tauri/target/release/gordium`.

## Configuration

- App identity and window settings: `src-tauri/tauri.conf.json` (`productName: Gordium`, `identifier: cat.local.gordium`)
- Window capabilities: `src-tauri/capabilities/default.json`
- Rust manifest and dependencies: `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock`
- Toolchains: `.node-version`, `package.json` (`packageManager`), and `rust-toolchain.toml`
- CI and dependency updates: `.github/workflows/ci.yml` and `.github/dependabot.yml` (configured for GitHub; run only when pushed to a remote)

## Troubleshooting

- **Port 1420 already in use**: Vite uses `strictPort: true` to stay aligned with `devUrl` in `src-tauri/tauri.conf.json`. Stop the existing process occupying port `1420` and retry.
- **Rust toolchain mismatch**: `rust-toolchain.toml` pins the Rust version and components. With `rustup`, missing components are installed automatically; with Homebrew Rust, ensure `rustc`, `cargo`, `rustfmt`, and `clippy` are up to date.
- **Missing Linux WebKitGTK packages**: Install `libwebkit2gtk-4.1-dev` (Tauri 2 uses WebKitGTK 4.1, not 4.0).

## Agent Instructions

Repository engineering instructions live in `AGENTS.md`, `.agent/rules/repository.md`, and `.agents/skills/`. See `START-HERE.md` for the original starter bundle overview.

## License

Gordium is licensed under the GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`). See [LICENSE](LICENSE) for the full text.
