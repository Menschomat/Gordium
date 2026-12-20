---
name: change-review
description: Review actual changes before handoff, after context recovery or for an independent code review.
---

# Review gate

Re-read AGENTS.md and the task. Identify the relevant base commit or starting state. Review the entire task diff, not just the working tree after commits. Inspect staged, unstaged and untracked names. For an initial repository inspect tracked files too. Avoid displaying secrets. Preserve unrelated work.

1. Trace each requirement to implementation and evidence. Look for regressions, unnecessary abstractions and dependencies. Check affected decisions and architecture boundaries.
2. Follow UI → API → Rust → error path. Check validation, Unicode, state recovery, accessibility, permissions and production behavior as applicable.
3. Examine negative tests, not just success cases. Look for disabled checks, removed assertions, changed scopes and stale mocks. Check lockfiles, generated output and CI privileges.
4. Compare documented commands and instruction paths to files on disk. If durable guidance changed, update the relevant canonical source. Do not weaken rules or grow a diary.
5. Run relevant checks and pnpm verify when available. Review git status, commits and remaining limitations. For review-only tasks report findings by severity with file locations without editing. For implementation fix in-scope issues and rerun affected checks.

Report concrete results: change summary, PASS/FAIL/BLOCKED/NOT RUN per check, manual steps, real commit hashes and remaining risks. Never represent unrun CI, signing, packaging or native execution as proven.
