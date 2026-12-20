---
name: repo-workflow
description: Plan coherent changes, create authorized Conventional Commits, manage docs, CI and dependency updates.
---

# Development workflow

Inspect first, state a short plan for substantial work, implement the smallest coherent increments, test, review and document. For long tasks keep a short handoff plan, not a conversation log. Preserve unrelated user and staged work. Ask before touching ambiguous changes.

## Commits

If authorized, initialize main only in an independent new directory. Keep bundle files tracked in a separate initial docs commit after review. Commit at logical boundaries, e.g. `docs(project): add engineering instructions`, `chore(project): scaffold tauri desktop app`, `build(tooling): configure quality checks`, `feat(greeting): add validated desktop greeting`, `ci: verify desktop builds`, `docs: document development workflow`. Adapt to actual changes. Keep related tests with behavior. Stage explicit paths, inspect staged names and diff safely, check staged whitespace and run appropriate checks. Never commit unrelated staged content. English imperative lowercase subject, no period, ideally ≤72 characters. Use type(scope): description, optional body and breaking-change footer. Verify actual hashes. No identity changes, bypasses, pushes, releases or history edits. Report signing or identity blockers.

## CI during setup

Configure GitHub Actions on pull requests, pushes to main and manual dispatch. Read desktop-security. Use concurrency cancellation, pinned pnpm/Node/Rust from repo settings, frozen pnpm installation, locked Cargo resolution, required OS packages per current Tauri docs and safe dependency caches. Run pnpm verify on Linux and native production compile checks on Linux, Windows and macOS, without signing or deployment. Avoid duplicate frontend builds where practical. Verify action refs; never guess SHAs. Configure weekly Dependabot npm at /, cargo at /src-tauri and github-actions at /, grouped minor/patch where appropriate, conventional prefixes, no automerge. Do not claim branch protection is active without evidence.

## Documentation

README: actual prerequisites, install, `pnpm dev` versus `pnpm tauri dev`, checks, production build, troubleshooting and configuration. CONTRIBUTING: workflow, tests, commits, dependency review and completion criteria. docs/architecture.md: data flow, boundaries, state, error mapping, security and extension examples. For significant decisions use docs/decisions/NNNN-title.md: status, context, choice, alternatives, consequences and reconsideration triggers. Supersede rather than silently rewriting accepted decisions. Update AGENTS.md when durable rules or commands change. Avoid duplicating lockfile versions in prose.
