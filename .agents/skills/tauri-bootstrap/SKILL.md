---
name: tauri-bootstrap
description: Initialize a new Tauri 2 desktop repository from this instruction bundle. Use only for explicit first setup, not routine feature work.
---

# Bootstrap a minimal working app

## 1. Preflight and decisions

Read AGENTS.md and repo-workflow. Read the remaining domain skills before their implementation phases. Inspect hidden files, Git root/status, existing manifests, installed tools, host, network access and platform prerequisites. If an app exists, stop and ask about migration. Do not inspect secret values. Confirm missing identity fields; never invent ownership, licenses, authors or remotes. State a short plan and proceed through safe steps, not just a plan.

Check official documentation and package registries at execution time: https://v2.tauri.app/start/prerequisites/ , https://v2.tauri.app/start/create-project/ , https://svelte.dev/ , https://tailwindcss.com/docs/installation/using-vite , https://vite.dev/ , https://pnpm.io/ and https://rustup.rs/ . Choose latest mutually compatible stable Tauri 2.x and corresponding plugins/CLI, Svelte with runes, Vite, TS, Tailwind with its official Vite plugin, pnpm, supported Node LTS and stable Rust. Verify engines, peer ranges, platform requirements and Cargo compatibility. Avoid prereleases and forced installs. If offline distinguish installed from verified latest; report blockers.

## 2. Scaffold without overwriting instructions

- Use the official create-tauri-app Svelte TypeScript template with pnpm. Inspect current CLI help first. Generate in a fresh temporary sibling or isolated temp directory, using the requested slug, display name and identifier. Never force overwrite or clear the destination. Inspect generated files including dotfiles, exclude .git, caches and build outputs, and merge only non-conflicting files. Preserve both hidden instruction folders and AGENTS.md. Remove only temporary files you created.
- Start at 0.1.0; align package.json, Cargo.toml and Tauri configuration. Keep platform icons needed for builds. Remove example logos, unused plugins and scaffold dependencies. Bind dev server locally by default; align devUrl, port, build hooks and frontendDist. Avoid recursive dev/build scripts.
- Pin exact selected pnpm in packageManager, Node LTS in .node-version and Rust in rust-toolchain.toml with rustfmt and clippy. Use the supported stable edition. Commit pnpm-lock.yaml and src-tauri/Cargo.lock. Use local Tauri CLI. Check dependency build script permissions individually.

## 3. Build one vertical slice

Read svelte-ui, rust-native, tauri-ipc, desktop-security and test-verify. Build only an offline greeting form. Trim surrounding whitespace, reject blank input and limit normalized names to 80 Unicode scalar values in Rust. Align frontend feedback for ordinary Unicode input; document any normalization differences. Return `Hello, Alice!` for Alice. No credentials, settings, network, router, custom title bar, analytics or updater. Use a sensible resizable desktop window and minimum size.

## 4. Tooling, CI and docs

Implement the scripts and checks in test-verify and repo-workflow. Configure .editorconfig, .gitattributes, .gitignore, Prettier with compatible Svelte and Tailwind plugins, ESLint flat config, rustfmt and Clippy. Ignore generated output, not lockfiles or instructions. Use LF, UTF-8, final newline, two frontend spaces, four Rust spaces. Prefer single quotes, semicolons, width 100. Respect formatter exceptions.

Create README.md, CONTRIBUTING.md and docs/architecture.md from the actual implementation. Record why Vite without SvelteKit and typed IPC fit this app. Update AGENTS.md with real commands and paths, retain routing. Do not make empty directories, dummy documentation or speculative layers. Follow the logical commit workflow throughout, not one large final commit.

## 5. Exit

Run pnpm verify, then a native non-bundled production build and real desktop smoke test where supported. Review with change-review. Report resolved versions, decisions, checks, commit hashes, remaining manual steps and exact start commands. Distinguish CI configured from CI executed. No signing, release or push.
