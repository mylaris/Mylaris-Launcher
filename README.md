# Mylaris Launcher

Desktop Minecraft launcher built on top of the Modrinth App (`theseus`) with a pastel-purple default theme, Vencord-style custom CSS theming, CurseForge integration, Minecraft Bedrock Edition support, live Original Modrinth App instance sync, and enhanced Discord Rich Presence.

## Key Features

- **Theme System**: Pastel purple default theme plus Vencord-compatible `.theme.css` files, Quick CSS, custom accent colors, and corner radius overrides.
- **CurseForge Integration**: Browse, filter, install, link, and update CurseForge mods and modpacks alongside Modrinth projects. Official releases embed the build-time CurseForge API key; local dev builds can override it via `CURSEFORGE_API_KEY`.
- **Minecraft Bedrock Edition Tab**: Launch and manage Bedrock Edition alongside Java instances.
- **Original Modrinth App Live Sync**: Optional shared folder and live instance synchronization with an existing Modrinth App installation.
- **Discord Rich Presence**: Displays active instance metadata, timestamps, and auto-reconnects when Discord restarts.
- **Windows Releases**: Automated NSIS installer builds via GitHub Actions (`.github/workflows/mylaris-release.yml`).

## Repository Structure

| Path | Description |
| --- | --- |
| `apps/app/` | Tauri v2 desktop host (`theseus_gui`), IPC commands, ACLs, icons, and packaging config |
| `apps/app-frontend/` | Vue 3 + TypeScript + Tailwind frontend |
| `packages/app-lib/` | Core Rust backend library (`theseus`) |
| `packages/ui/` | Shared Vue component library (`@modrinth/ui`) |
| `packages/assets/` | Shared styles, theme variables, and icons (`@modrinth/assets`) |
| `packages/api-client/` | Shared API client (`@modrinth/api-client`) |
| `docs-mylaris/` | Mylaris Launcher user and configuration documentation |

Supporting Rust and JS crates required by the launcher live alongside these directories under `packages/`. Unused upstream monorepo apps (`frontend`, `labrinth`, `docs`, `app-playground`, `meta-generator`) and unrelated packages have been removed.

## Documentation

- [Themes & Custom CSS](docs-mylaris/themes.md)
- [CurseForge Integration](docs-mylaris/curseforge.md)
- [Minecraft Bedrock Edition](docs-mylaris/bedrock.md)
- [Original Modrinth App Sync](docs-mylaris/original-launcher-sync.md)
- [Modrinth Update Sync](docs-mylaris/modrinth-sync.md)

## Development

Prerequisites: Node.js `>= 24.15.0`, `pnpm`, Rust toolchain (`rust-toolchain.toml`), Java JDK (for Gradle helper build in `packages/app-lib/java`), and Tauri v2 platform prerequisites.

```powershell
# Install workspace dependencies
pnpm install

# Frontend typecheck and production bundle
cd apps/app-frontend
npx vue-tsc --noEmit
npx vite build

# Desktop Rust host build
cd ../..
cargo build -p theseus_gui
```

## License & Attribution

Mylaris Launcher is a fork of the open-source [Modrinth App](https://github.com/modrinth/code). Packages are licensed under their respective licenses; see [COPYING.md](COPYING.md) for details, including GPL-3.0-only terms and upstream branding restrictions.
