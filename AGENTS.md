# Mylaris Launcher Repository

This repository contains **Mylaris Launcher**, a trimmed fork of the Modrinth App monorepo containing only the desktop launcher and its required JS/Rust dependencies. When entering a package to edit or analyse, read its `AGENTS.md` if present.

## Architecture

- **Monorepo tooling:** Turborepo (`turbo.jsonc`) + pnpm workspaces (`pnpm-workspace.yaml`)
- **Frontend:** Vue 3, TypeScript, Tailwind CSS v3
- **Backend:** Rust (`theseus` core library + Tauri v2 host `theseus_gui`)
- **Indentation:** follow `.editorconfig`; tabs for frontend, spaces for backend

### Apps (`apps/`)

| App | Description |
| --- | --- |
| `app-frontend` | Desktop app frontend (Vue 3 + TypeScript) |
| `app` | Desktop app host (Tauri v2, Rust) |

### Key Packages (`packages/`)

| Package | Description |
| --- | --- |
| `app-lib` | Core desktop app library (`theseus`, Rust) |
| `ui` | Shared Vue component library (`@modrinth/ui`) |
| `assets` | Styling, theme variables, and icons (`@modrinth/assets`) |
| `api-client` | Shared API client (`@modrinth/api-client`) |
| `blog` | Blog/changelog data used by `@modrinth/ui` |
| `utils` | Shared TypeScript utilities |
| `tooling-config` | ESLint, Prettier, TypeScript configs |

Additional Rust path crates under `packages/` (`ariadne`, `async-minecraft-ping`, `minecraft-meta-manifest`, `modrinth-app-analytics-sdk`, `modrinth-app-analytics-types`, `modrinth-content-management`, `modrinth-sandbox`, `modrinth-skin-rendering`, `path-util`, `serde-binhum`, `toasty`) are transitive dependencies of `theseus` / `theseus_gui`.

## Dev & Verification Commands

- **Install dependencies:** `pnpm install`
- **App dev:** `pnpm app:dev`
- **Frontend typecheck:** `npx vue-tsc --noEmit` (inside `apps/app-frontend`)
- **Frontend build:** `npx vite build` (inside `apps/app-frontend`)
- **Rust check / build:** `cargo check -p theseus_gui` / `cargo build -p theseus_gui`
- **Pre-PR commands:** `pnpm prepr:frontend:app`, `pnpm prepr:frontend:lib`

## Project-Specific Instructions

- [`apps/app-frontend/AGENTS.md`](apps/app-frontend/AGENTS.md) — Desktop app frontend
- [`packages/app-lib/AGENTS.md`](packages/app-lib/AGENTS.md) — Desktop app library (Rust, `theseus`)
- [`packages/ui/AGENTS.md`](packages/ui/AGENTS.md) — Shared UI components
- [`packages/api-client/AGENTS.md`](packages/api-client/AGENTS.md) — API client
- `docs-mylaris/` — Mylaris Launcher user-facing documentation

## Skills

Task-specific instructions live in `.agents/skills/<name>/SKILL.md`:

- `figma-mcp` — implementing a draft Figma design or link
- `tanstack-query` — `useQuery`, `useMutation`, cache invalidation
- `cross-platform-pages` — shared pages
- `api-module` — adding an endpoint module to `packages/api-client`
- `i18n-pass` — localizing hard-coded strings
- `review-changelog` — reviewing `packages/blog/changelog.ts`
- `options-syncing-update` — updating game options sync catalog for a new Minecraft version

## Code Guidelines

- Stay within the scope of the request. Fix the cause, not the symptom.
- Avoid heading comments like `=== Helper methods ===`; prefer doc comments and self-documenting code.
- Never commit hardcoded secrets, personal machine paths, `.env` secrets, or local toolchain configs.
- Zero emojis in code, UI, comments, commit messages, and documentation.
