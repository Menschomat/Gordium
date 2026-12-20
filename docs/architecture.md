# Architecture

Gordium is an offline Tauri 2 desktop application with a thin Svelte frontend and authoritative validation in Rust.

## Data Flow

```text
GreetingForm.svelte (Svelte 5 runes, form & accessible status)
  -> src/lib/features/greeting/api/greet.ts (typed invoke wrapper & error narrowing)
  -> @tauri-apps/api/core invoke('greet', { name })
  -> src-tauri/src/lib.rs (tauri::generate_handler![commands::greeting::greet])
  -> src-tauri/src/commands/greeting.rs (greet -> build_greeting)
```

## Boundaries

- **UI (`src/App.svelte`, `src/lib/features/*/components/`)**: Handles presentation, keyboard interaction, local UX feedback, pending guards, and accessible announcements. Direct imports of `@tauri-apps/api` and `@tauri-apps/api/*` in `.svelte` files are forbidden by ESLint (`no-restricted-imports`).
- **Feature API (`src/lib/features/*/api/`)**: Owns command names, payload construction, response narrowing, and mapping unknown errors to safe frontend error codes.
- **Rust IPC & Domain (`src-tauri/src/commands/`)**: Treats all IPC arguments as untrusted, performs authoritative validation, and returns plain serializable results and stable error codes.
- **App Entry (`src-tauri/src/lib.rs`, `src-tauri/src/main.rs`)**: Registers commands once and launches the Tauri runtime.

## State and Concurrency

- UI state lives locally inside components using Svelte 5 runes (`$state`, `$derived`).
- No global store library or router is used.
- `GreetingForm.svelte` prevents duplicate submits via a disabled button, an `isSubmitting` guard, and a monotonic `requestId` counter so stale async responses cannot overwrite newer state. Controls are restored in `finally`.

## Validation and Error Mapping

- **Input**: Trimmed before checking emptiness or length.
- **Length**: Enforced in Rust with `trimmed.chars().count() <= 80` (Unicode scalar values). The frontend mirrors this with `Array.from(value.trim()).length` and intentionally omits HTML `maxlength` so UTF-16 surrogate pairs (such as emoji) are counted consistently.
- **Normalization note**: Both sides count Unicode scalar values rather than extended grapheme clusters; combining sequences (for example, base letter + combining mark or ZWJ emoji sequences) count as multiple scalar values.
- **Error codes**: Rust `GreetingError` serializes via `#[serde(rename_all = "snake_case")]` to `'empty_name'` or `'name_too_long'`. Unexpected responses or rejections map to `'unexpected_error'` with a generic user-facing message so internal details are never leaked.

## Security

- **`withGlobalTauri: false`** in `src-tauri/tauri.conf.json`.
- **Capabilities**: `src-tauri/capabilities/default.json` scopes `core:default` strictly to the `main` window. Unused plugins (including `opener`) are removed.
- **Production CSP**: Restricts scripts, styles, fonts, and images to local origins (`'self'`, plus `data:` for images), allows IPC via `connect-src ipc: http://ipc.localhost`, and blocks `object-src`, `base-uri`, and `frame-ancestors`.
- **Offline by default**: No external network requests, analytics, updaters, or secrets are included.

## Adding a Feature

1. Add a pure helper and `#[tauri::command]` under `src-tauri/src/commands/<feature>.rs`, export it from `mod.rs`, and register it in `src-tauri/src/lib.rs`.
2. Add unit tests for validation and error serialization in Rust.
3. Add a typed IPC wrapper in `src/lib/features/<feature>/api/<action>.ts` with runtime narrowing and unit tests.
4. Build the UI under `src/lib/features/<feature>/components/` using Svelte 5 runes and colocated Testing Library tests.
5. Review any new Tauri permissions or CSP directives with `.agents/skills/desktop-security/SKILL.md`.
