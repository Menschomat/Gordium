---
name: rust-native
description: Implement Rust business logic, native operations, error handling, shared state or Tauri initialization.
---

# Native implementation

Inspect src-tauri/Cargo.toml, lib.rs, main.rs, commands and tests. Keep the entry point thin, register commands in lib.rs, use commands/<feature>.rs for IPC boundaries. For small logic prefer a pure helper next to the command over speculative services. Extract services, domain models or managed state only when responsibilities warrant it.

- Use idiomatic snake_case, PascalCase types, narrow visibility, borrowing and explicit ownership. Avoid unnecessary clones, allocations, globals and unsafe code. Prefer Result with ? for recoverable errors and Option for absence. No panic or unwrap in recoverable paths. Preserve diagnostic context internally without leaking sensitive details.
- Validate input independently. For greetings trim, reject empty and check `name.chars().count()` against 80 after trimming. Return plain text. Test helpers without launching the runtime.
- Keep short pure commands synchronous. Move blocking or CPU-heavy work off UI and async executor threads using appropriate supported APIs. Minimize shared state; never hold a blocking lock over await. Isolate platform-specific behavior. Restrict files to intended locations and account for symlinks when paths are introduced.
- Run rust:fmt:check, rust:check, rust:lint and rust:test via pnpm after setup. Review new permissions and IPC surfaces with desktop-security and tauri-ipc.
