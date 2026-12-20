# Contributing

## Workflow

1. Inspect the repository state (`git status`) and relevant files before editing.
2. Follow the rules in `AGENTS.md` and the applicable skills under `.agents/skills/`.
3. Keep changes focused, minimal, and organized by feature under `src/lib/features/<feature>/` and `src-tauri/src/commands/`.
4. Write colocated tests alongside behavior changes.

## Checks and Testing

- Run targeted checks while iterating (`pnpm test`, `pnpm lint`, `pnpm check`, `pnpm rust:test`).
- Run `pnpm verify` before completion.
- For IPC or native behavior changes, run `pnpm tauri build --no-bundle` and verify the native desktop app; browser mocks do not prove command registration.
- Do not bypass ESLint rules (such as the restricted direct `@tauri-apps/api` import rule in `.svelte` files), Clippy warnings, or strict TypeScript settings.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/):

- Format: `type(scope): imperative lowercase subject` (no trailing period, ideally <= 72 characters).
- Keep commits small, logical, and free of unrelated staged changes.
- Do not commit secrets, `.env` files, or generated build outputs.

## Dependencies

- Prefer standard platform and library capabilities over new packages.
- Before adding dependencies, review maintenance, license, advisories, platform support, and install scripts.
- Commit `pnpm-lock.yaml` and `src-tauri/Cargo.lock` together with manifest changes.
- Weekly grouped minor/patch updates are configured in `.github/dependabot.yml` with no automerge.

## Completion Criteria

- All relevant tests and `pnpm verify` pass.
- Diff and untracked files are reviewed against `change-review`.
- Documentation (`README.md`, `docs/architecture.md`, `AGENTS.md`) matches actual commands and paths.
- Report check outcomes accurately as `PASS`, `FAIL`, `BLOCKED`, or `NOT RUN`, including any untested platforms or manual steps.
