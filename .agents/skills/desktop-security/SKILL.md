---
name: desktop-security
description: Review Tauri capabilities, CSP, sensitive storage, dependencies, CI permissions, configuration or new trust boundaries.
---

# Security checklist

Map untrusted inputs, privileged actions, outputs and intended webviews. Inspect actual config and capability files, not just defaults. Review https://v2.tauri.app/security/ for installed Tauri behavior.

- Remove unused plugins and scopes. Grant only necessary permissions to intended windows. Review combined capabilities and default exposure of custom commands separately; plugin ACLs alone are not proof of custom command restriction. Keep global API exposure off. Avoid shell, arbitrary paths, remote content and broad network permissions.
- Configure a restrictive production CSP allowing only required local resources and Tauri IPC origins for supported platforms. Isolate dev HMR exceptions. Avoid unsafe-eval, unjustified inline exceptions and broad wildcards. Test bundled assets and IPC with production policy. Record untested platforms.
- VITE_ values and compiled binaries are public. Use a trusted backend for shared confidential credentials, OS credential storage for user secrets when needed, CI secret stores for signing. No secrets in examples, logs, prompts, diffs, tests or build artifacts. Never print environment values. Ignore `.env` and `.env.*` except harmless `.env.example`; create examples only when needed. Ignore private keys and signing materials. If exposure is suspected stop, report location without value and recommend rotation; no unilateral history rewrite.
- Prefer standard functionality. Before adding packages review necessity, maintenance, license, advisories, supported platforms and install scripts. Inspect lockfile changes, run available pnpm and Rust advisory checks, document unresolved findings. Do not force upgrades or install global tools without approval.
- CI: minimal read permissions, trusted actions pinned to verified full commit SHAs with version comments, no secrets for untrusted PRs, no pull_request_target running PR code. Do not grant publishing permissions. Check staged files for sensitive content without exposing values.
