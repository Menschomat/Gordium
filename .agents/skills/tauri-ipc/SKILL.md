---
name: tauri-ipc
description: Design or change Tauri commands, invoke calls, payloads, events, serialization and frontend-safe errors.
---

# IPC boundary

Trace one complete path: Svelte form → `src/lib/features/greeting/api/greet.ts` → `invoke` from `@tauri-apps/api/core` → registered Rust command → pure validation and greeting helper. Use the equivalent feature path for other tasks. Avoid generic transport frameworks.

1. Inspect existing names, argument casing, response shape and rejected values on both sides. Define the contract before editing. Example: `greet`, payload `{ name: string }`, string result, stable safe rejection codes `empty_name` and `name_too_long`.
2. Keep command names and payload construction inside typed API functions. `invoke<string>('greet', { name })` is a compile-time promise, not runtime validation. Narrow uncertain payloads. Map unknown failures to safe generic feedback.
3. Register commands once and check accessibility from intended windows. Use idiomatic Rust internally, camelCase at JS boundaries and explicit Serde naming where needed. Treat all arguments as untrusted; validate in Rust. Never return raw OS errors or secrets.
4. For events scope recipients, validate payloads and release listeners on teardown, including asynchronous registration races. Prefer request/response for ordinary queries.
5. Test API command name and payload, errors and Rust behavior. Verify actual IPC from the desktop app; a mocked browser cannot prove registration. Review permissions and update contracts/docs together.
