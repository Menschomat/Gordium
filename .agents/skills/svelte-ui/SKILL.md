---
name: svelte-ui
description: Build or review Svelte runes, strict TypeScript, Tailwind styling, feature state and accessible desktop forms.
---

# Frontend development

Inspect adjacent components, existing tokens and package versions. Keep App.svelte as composition root, main.ts as entry, app.css for Tailwind and minimal global styles. Use `src/lib/features/<feature>/` for components, API, state and colocated tests. Share only when concrete reuse appears. Configure `$lib` consistently in Vite, TypeScript and Vitest. PascalCase.svelte, kebab-case.ts, camelCase values and PascalCase types.

- Use typed $props, $state and $derived. Use $effect only to synchronize external effects, not to compute state. Prefer native event attributes, local state and simple composition. Avoid unnecessary stores, wrappers and barrel files.
- Enable strict TS and compatible strict options such as noUncheckedIndexedAccess, exactOptionalPropertyTypes and verbatimModuleSyntax. Prefer unknown plus narrowing, type-only imports and discriminated unions. Avoid any, unsafe casts and unhandled promises.
- Current Tailwind Vite plugin and CSS-first import for compatible releases. Use complete statically discoverable class names, theme tokens for repeated decisions and minimal global CSS. No external assets. Check contrast, system dark mode, zoom, small windows, focus and reduced motion.
- Use semantic form submission with preventDefault, native labels, keyboard interaction, disabled submit while pending and a handler guard. Announce status and errors appropriately. Clear stale feedback, handle rejection, restore controls in finally. Guard stale results if input can change while pending. Never render untrusted raw HTML.
- For greeting length use code points, not JS string.length or HTML maxlength alone; e.g. `Array.from(name.trim()).length`. Rust is authoritative. Test emoji and accents. Do not call invoke from UI; use tauri-ipc. Verify with test-verify.
