# Crash Doctor

Crash Doctor is a local diagnostics analyzer built into Mylaris Launcher, inspired by Crash Assistant.

## What It Does
- Captures a snapshot of active `mods/*.jar` files each time an instance launches (stored under the launcher cache directory `crash_doctor/`).
- Collects the latest `crash-reports/*.txt`, `hs_err_pid*.log`, `logs/latest.log` (tail up to 512 KB), and `logs/launcher_log.txt`.
- Runs a deterministic local Rust rule engine to detect:
  - Out-of-memory errors (`OutOfMemoryError`, `Direct buffer memory`, `Metaspace`, Windows exit code `-805306369`) with one-click RAM increase recommendations.
  - GPU driver and native crashes (`nvoglv64.dll`, `atio6axx.dll`, `amdxc64.dll`, `igxelpicd64.dll`, `GLFW error`, `EXCEPTION_ACCESS_VIOLATION`).
  - Integrated GPU warnings when graphics or memory crashes occur.
  - Java version mismatches (`UnsupportedClassVersionError` with detected required Java major version).
  - Missing, incompatible, or duplicate mods (Fabric, Forge, NeoForge).
  - Mixin errors and suspected culprit mods matched against installed `mods/*.jar` files, prioritizing recently added or updated mods.
- Displays mod changes (`added`, `updated`, `removed`) since the previous launch.

## Quick Actions
- Disable suspected `.jar` mods directly.
- Apply recommended RAM allocation to the instance.
- Open diagnostic log files directly in your default editor.
- Jump to Instance Settings for Java version changes.
- Manually upload a redacted combined log to `mclo.gs` (Minecraft/Modrinth tokens and OS usernames in paths are automatically censored before upload) and copy the link to your clipboard.

## Settings & Manual Trigger
- When Minecraft exits unexpectedly with a non-zero exit code (and was not stopped by the user), Crash Doctor opens automatically.
- You can disable automatic opening in **Settings -> Behavior -> Auto-open Crash Doctor on game crash**.
- You can also run Crash Doctor manually at any time from an instance's **Logs** tab.
