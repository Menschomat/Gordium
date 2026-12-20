---
name: test-verify
description: Set up checks or validate changes using Svelte Testing Library, Vitest, Rust tests, static checks and native smoke testing.
---

# Verification contract

Use actual existing scripts. During bootstrap create these portable root pnpm scripts using local tools. Keep validation non-mutating for source files and fail on the first failing required check.

| Script | Behavior |
|---|---|
| dev / build / tauri | Vite dev / Vite build / local Tauri CLI |
| check | svelte-check using the project TS config, plus TS checks for uncovered tooling |
| lint / lint:fix | ESLint flat config, zero warnings / explicit fix mode |
| format / format:check | Prettier write or check plus matching Rust format operation |
| test / test:watch | vitest run / vitest |
| rust:fmt / rust:fmt:check | cargo fmt --manifest-path src-tauri/Cargo.toml --all, add -- --check for verification |
| rust:check | cargo check --locked --manifest-path src-tauri/Cargo.toml --all-targets |
| rust:lint | cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings |
| rust:test | cargo test --locked --manifest-path src-tauri/Cargo.toml |
| test:all | test then rust:test |
| verify | format:check, lint, check, rust:check, rust:lint, test:all, build |

Use compatible TypeScript and Svelte ESLint rules, accessibility diagnostics and promise checks. Restrict direct Tauri core imports in Svelte files via ESLint no-restricted-imports, covering namespace imports as well. Verify with a temporary negative case and remove only your test change. Do not lint generated outputs.

Configure Vitest with a browser-capable DOM environment and Svelte Testing Library using compatible client resolution. Test visible interactions and accessible status, not component internals. Mock IPC at the boundary, reset mocks, use a controlled pending promise for duplicate submits. Cover initial display, valid submission, blanks, spaces, excessive length, Unicode, safe failures and recovery. Verify command name and payload. Rust tests cover trimming, blank rejection, lengths 80 and 81 and multibyte text. For bugs demonstrate a regression test where feasible.

Run targeted checks while iterating, pnpm verify at handoff. Separately use `pnpm tauri build --no-bundle` where supported. Smoke test real desktop IPC, invalid input, keyboard and theme. Check production CSP in the production build, not just Vite. Record exact failures or unavailable host prerequisites. Never treat a browser mock as native verification.
