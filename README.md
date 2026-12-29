# Mylaris Launcher

A customized fork of Modrinth App featuring built-in CurseForge browsing and modpack updates, pastel-purple and Vencord-style custom CSS themes, a Minecraft Bedrock Edition tab, and instance synchronization.

## Download

Get the latest Windows installer from the Releases page:

https://github.com/mylaris/Mylaris-Launcher/releases/latest

## Features

- **Modrinth & CurseForge in one place**: Browse and install modpacks, mods, resource packs, and shaders from both Modrinth and CurseForge with no API key setup required in official builds.
- **Modpack linking & safe updates**: Link existing or installed CurseForge modpacks and update them while keeping saves, options, and user-added mods intact.
- **Automatic dependency resolution & Modrinth mirroring**: Resolves required dependencies and mirrors restricted files by SHA1 from Modrinth when available, with a `Downloads` watcher fallback.
- **Custom themes**: Default pastel-purple theme plus Vencord-style `.theme.css` files, Quick CSS, accent color, and corner radius overrides.
- **Minecraft Bedrock tab**: Integrated Bedrock Edition launcher tab alongside Java instances.
- **Instance synchronization**: Sync content files and import packs across instances.

## Documentation

User-facing guides live in [`docs-mylaris/`](docs-mylaris/):

- [CurseForge Integration](docs-mylaris/curseforge.md)
- [Custom Themes](docs-mylaris/themes.md)
- [Minecraft Bedrock](docs-mylaris/bedrock.md)
- [Modrinth Sync](docs-mylaris/modrinth-sync.md)
- [Original Launcher Sync](docs-mylaris/original-launcher-sync.md)

## Building from Source

Official releases include a CurseForge API key obfuscated at build time via GitHub Actions Secrets. When building locally, supply your own key through the `CURSEFORGE_API_KEY` environment variable (do not commit it):

```powershell
$env:SQLX_OFFLINE = "true"
$env:CURSEFORGE_API_KEY = "your-curseforge-api-key"
pnpm install --frozen-lockfile
cd apps/app
pnpm dlx @tauri-apps/cli@2 build --bundles nsis
```

## License

This repository is a fork of [Modrinth App (`modrinth/code`)](https://github.com/modrinth/code) and follows the repository licenses (GPL-3.0-only for `apps/app`). See [COPYING.md](COPYING.md) for details, including Modrinth branding restrictions.
