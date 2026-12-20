# 0001: Vite without SvelteKit and typed feature IPC

- **Status**: Accepted

## Context

Gordium is an offline Tauri 2 desktop application with a single-window UI and minimal native surface. The official `create-tauri-app` `svelte-ts` template defaults to SvelteKit with `@sveltejs/adapter-static` and `tauri-plugin-opener`, and examples often call `invoke` directly inside Svelte components.

## Decision

1. Use **Vite + `@sveltejs/vite-plugin-svelte` + Svelte 5 (runes)** without SvelteKit, extra routers, or state libraries.
2. Route all Tauri IPC through **typed feature API modules** (`src/lib/features/<feature>/api/`) and enforce that boundary with ESLint `no-restricted-imports` in `.svelte` files.
3. Remove unused template plugins (`tauri-plugin-opener`) and keep `withGlobalTauri: false`.

## Alternatives

- **SvelteKit with static adapter**: Adds routing, SSR/prerender config, `svelte-kit sync`, and extra dependencies not needed for a single-window desktop app.
- **Direct `invoke` calls in `.svelte` components**: Couples UI markup to IPC command names, payload shapes, and error strings, making mocking and review harder.

## Consequences

- Smaller dependency graph, faster startup/builds, and simpler TypeScript and Vitest configuration.
- Clear UI -> API -> Rust separation enforced automatically during `pnpm lint`.
- Adding a router or multi-window navigation later is an explicit architectural decision rather than accidental scaffolding.

## Reconsideration Triggers

- If Gordium grows into a deeply nested multi-view application where URL-based routing, layouts, or navigation state provide clear value.
- If a feature requires external links or native file dialogs, add only the minimal required Tauri plugin and capability scope in a reviewed change.
