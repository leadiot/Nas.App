# Songguo (Nas.Net) Desktop Client

English | [简体中文](README.md)

Songguo (Nas.Net) is a cross-platform private cloud storage application for individuals, families and small teams. It runs directly on hardware you already own — an idle computer, a NAS, any available machine — turning it into a data sync and backup center that you fully control. All data is transferred and stored over your local network; nothing passes through a third-party cloud.

This repository is the desktop client: it talks to the Nas.Net server and provides remote file browsing, two-way sync, a recycle bin, notes / GTD tasks and media preview.

## Features

- **Device binding**: enter service address, device code and device password manually; on mobile you can scan a QR code (from a screenshot or an image file); a built-in demo account gives a one-click trial; terms of service and privacy policy must be accepted before binding and are readable offline.
- **Remote spaces**: browse and operate on device, public and private spaces; restore or permanently delete from the recycle bin; search and per-column settings.
- **Two-way sync**: map several remote directories to local folders, with a background scheduler, local filesystem watching, chunked transfers, retries, sync logs and whole-file checksum verification.
- **Media and text**: images, audio and video stream straight from the server without downloading; text, image, audio, video, office and archive libraries are browsable by category; unknown types can be handed to the system default application.
- **Notes**: stored locally and synced with the server, supporting plain text, rich text (HTML) and Markdown content types with an editor that follows the type — Markdown gets a formatting toolbar and read-only preview, rich text supports font size, colour, alignment and lists.
- **Tasks (GTD)**: task lists and to-dos with priority, reminder time and completion state, synced with the server.
- **Utilities**: contacts, SMS messages and TOTP authenticators managed locally and synced, with import and export.
- **Tabs and tray**: pages open as tabs; minimize to the system tray, start on login, remember the window position.
- **Interface**: light / dark / follow-system themes, and Simplified Chinese, Traditional Chinese and English.
- **Auto-update**: the built-in updater checks and installs new versions from your own update source.

## Screenshots

The shots below come from the Windows and Android clients; the full gallery lives in [screenshots](screenshots) (`wos-*` and `web-*` show the web client, for reference).

### Windows

| | | |
| :---: | :---: | :---: |
| <img src="screenshots/win-11-bind.png" width="300" alt="Device binding"><br>Device binding | <img src="screenshots/win-20-home.png" width="300" alt="Home"><br>Home and shortcuts | <img src="screenshots/win-30-sync.png" width="300" alt="Sync"><br>Sync manager |
| <img src="screenshots/win-33-files.png" width="300" alt="Local files"><br>Local files | <img src="screenshots/win-41-devices.png" width="300" alt="Remote spaces"><br>Remote spaces | <img src="screenshots/win-44-trash.png" width="300" alt="Recycle bin"><br>Recycle bin |
| <img src="screenshots/win-67-notes.png" width="300" alt="Notes"><br>Notes | <img src="screenshots/win-68-gtd.png" width="300" alt="Tasks"><br>Tasks (GTD) | <img src="screenshots/win-69-otp.png" width="300" alt="Authenticator"><br>Authenticator |
| <img src="screenshots/win-72-image.png" width="300" alt="Image preview"><br>Image preview | <img src="screenshots/win-74-video.png" width="300" alt="Video playback"><br>Video playback | <img src="screenshots/win-51-config.png" width="300" alt="Settings"><br>Settings |

### Android

| | | |
| :---: | :---: | :---: |
| <img src="screenshots/aos-12-bind.png" width="170" alt="Device binding"><br>Device binding | <img src="screenshots/aos-20-home.png" width="170" alt="Home"><br>Home | <img src="screenshots/aos-33-files.png" width="170" alt="Local files"><br>Local files |
| <img src="screenshots/aos-40-remote.png" width="170" alt="Remote spaces"><br>Remote spaces | <img src="screenshots/aos-67-notes.png" width="170" alt="Notes"><br>Notes | <img src="screenshots/aos-68-gtd.png" width="170" alt="Tasks"><br>Tasks (GTD) |
| <img src="screenshots/aos-72-image.png" width="170" alt="Image preview"><br>Image preview | <img src="screenshots/aos-74-video.png" width="170" alt="Video playback"><br>Video playback | <img src="screenshots/aos-52-about.png" width="170" alt="About"><br>About |

## Tech stack

Tauri 2 + Rust (edition 2024) + Vue 3 (`<script setup>` + Composition API) + Vite, with SQLite (SeaORM) for local data.

## Platform support

| Platform | Package | Status |
| --- | --- | --- |
| Windows x86_64 | NSIS `*-setup.exe` + portable `*-portable.zip` | Released, built in CI |
| Linux x86_64 | `.deb` + `.AppImage` + portable `*-portable.zip` | Built in CI |
| Android | Universal APK + AAB + per-ABI APKs | Built in CI on tags (arm64-v8a / armeabi-v7a / x86 / x86_64); debugging below |
| iOS | IPA | Not supported yet |

## Requirements

- Node.js 20.19+ or 22.12+ (required by Vite 8)
- Rust stable (for the `tauri` 2.12 toolchain)
- Platform dependencies:
  - Windows: Microsoft Visual C++ Build Tools, WebView2 runtime (preinstalled on Windows 11)
  - Linux: `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
  - Android: Android SDK (with NDK) and a JDK (Android Studio's bundled JBR works)

## Quick start

```powershell
npm ci
npm run tauri dev        # development (recommended; restart after changing Rust commands)
npm run dev              # frontend only - no Tauri APIs in the browser preview
npm run build            # build the frontend into dist
```

Backend checks and tests:

```powershell
cd src-tauri
cargo check
cargo test --lib         # the only automated test entry point (unit tests live in #[cfg(test)] modules)
```

There is no linter or frontend test runner, and `vite build` will not catch undefined variables (a missing `ref` import, for example). Verify view changes in `npm run tauri dev`.

## Android debugging

The Android project lives in `src-tauri/gen/android` and is built with a manual packaging script instead of the Tauri CLI:

```powershell
# terminal A: frontend dev server (the debug build loads devUrl, so skipping this leaves the app blank)
npm run dev -- --host 127.0.0.1 --port 1420 --strictPort

# terminal B: physical device (arm64-v8a) or emulator (x86_64)
powershell -ExecutionPolicy Bypass -File scripts\build-android-debug.ps1 -Abi arm64-v8a
```

The script compiles the Rust library into `jniLibs`, runs Gradle, then `adb reverse tcp:1420`, installs and launches the APK. Use `-Serial` to pick a device, `-SkipInstall` to build only, `-Strip` to strip debug symbols, and `-GradleInitScript` when Gradle dependency downloads are slow. Bind with an Android terminal code (types=50).

This needs the Android SDK, NDK, a JDK, and the `aarch64-linux-android` / `x86_64-linux-android` Rust targets. `tauri.settings.gradle`, `app/tauri.properties` and `app/tauri.build.gradle.kts` are generated and gitignored; run `npm run tauri android init` once after a fresh clone.

On first launch the app opens the system settings page and asks for "All files access" (Android 11+; storage read/write on older versions). Syncing and the local folder picker require this permission.

Debugging:

- **WebView / frontend**: debug builds enable WebView remote debugging — open `chrome://inspect/#devices` (or `edge://inspect`) on the desktop and inspect the `com.scm.nas` WebView. Frontend changes hot-reload through Vite.
- **Rust logs**: `adb logcat -s RustStdoutStderr Tauri`; sync logs are also written inside the app sandbox and can be read with `adb shell run-as com.scm.nas cat files/logs/nas-YYYY-MM-DD.log`.
- **Rust changes**: rerun the packaging script (rebuilds the `.so`, reinstalls and relaunches); restart the process after changing a Rust command.

## Building and releasing

```powershell
npm run build:release          # Windows (NSIS)
npm run build:release:linux    # Linux (deb + AppImage, needs a machine with WebKitGTK)
.\scripts\pack.ps1             # One-shot packaging for the current platform: installers + portable + SHA256 + manifest
```

`scripts/pack.ps1` is the packaging script shared by local builds and CI: it detects the host platform (Tauri cannot cross-compile, so passing another platform fails), picks the matching `tauri.*.release.conf.json`, collects platform-specific installers / updater bundles / `.sig` files, builds a portable `*-portable.zip` (extract and run, no installer, no auto-update), and emits a `.sha256` per release file plus a `*.manifest.json` inventory. Output defaults to `artifacts/`; use `-OutputDir` to override and `-SkipBuild` to repackage existing artifacts. See the bundled `readme.txt` for details on each package.

A pull request against `master` triggers `.github/workflows/release.yml` for the frontend build and Rust unit tests (no packaging or publishing). Pushing a `vX.Y.Z` tag additionally builds Windows x86_64 and Linux x86_64 on two runners in parallel (Tauri cannot cross-compile, so one platform needs one machine), plus Android separately. `scripts/gen-latest-json.mjs` collects the desktop artifacts and their `.sig` files into `latest.json`, and all installers, portable bundles and checksums are attached to a GitHub Release.

Android release builds are signed in CI: configure the repository secrets `ANDROID_KEY_BASE64` (base64 of the upload keystore), `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD`. For local release builds, generate a keystore as described in the Tauri docs, write `src-tauri/gen/android/keystore.properties`, then run `npm run tauri android build`; without that file the output is unsigned. Android does not take part in auto-updates, so APK/AAB files must be distributed manually.

Configure `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` as repository secrets — one minisign key signs every platform, and its public key is embedded in `tauri.conf.json`. Set `TAURI_SIGNING_PRIVATE_KEY` to the complete `.key` file (both lines, including the `untrusted comment: …` line) or its base64; pasting only the second line makes the build fail with `Missing comment in secret key`. Leave the password secret empty if the key has none. The tag version must match `version` in `src-tauri/tauri.conf.json`.

After a release you still need to upload `latest.json` and the installers to the update source at `http://www.c-nas.net/updates/` before clients see the new version.

## Data directory and multiple instances

The data directory is resolved in this order: `--app-data <path>`, then the `NAS_DATA_DIR` environment variable, then `data` inside the directory you launched from. `nas.db`, `info.json`, `config.json` and `logs/` all live there, and `data/instance.lock` is held exclusively so only one instance can use a given directory. Launching from different directories therefore gives you independent accounts and sync states.

```powershell
Nas.Net.exe --app-data D:\nas-a
Nas.Net.exe --app-data D:\nas-b
```

## Repository layout

```
src/                    Vue 3 frontend
  api/                  Tauri invoke wrappers grouped by feature (index.js re-exports all)
  views/desktop/        desktop tabs: home/ local/ remote/ viewer/ settings/ about/ login/ app/
  views/mobile/         mobile pages: home/ local/ remote/ doc/ app/ viewer/ search/ profiles/ login/
  views/common/         shared preview state, app detail, quick entries
  components/           PageShell, DataTable, ColumnSettings, MediaView, ToastHost
  composables/          useTable, useRemoteExplorer, useColumnSettings, useTableExport, useToast
  layouts/              DesktopLayout (desktop), MobileLayout (mobile)
  i18n/messages/        flat zh-CN / zh-TW / en keys grouped by namespace
  desktopNav.js         desktop menu and mobile-only page registry
  pageKeys.js           single source of truth for all page keys
  navigate.js/mobileNav.js  desktop tabs and mobile back-stack navigation
  styles/main.css       theme variables, global controls, shared list-page skeleton
src-tauri/src/          Rust backend
  commands/             #[tauri::command] functions grouped by feature
  api/                  Nas.Net HTTP protocol (envelope, tokens, endpoints) grouped by feature
  db/                   SeaORM entities, schema, versioned migrations
  sync/                 sync engine: scheduler, watcher, upload/download, chunks, paths, filters, logs
  plugins/              Android media and storage bridges
  startup.rs            data directory resolution and the single-instance lock
  state.rs/config.rs/session.rs/local_fs.rs/logger.rs/error.rs  infrastructure
docs/spec/              per-phase requirements and task docs (p3 remote file ops ... p9 GTD sync)
scripts/                release and Android build helpers
screenshots/            UI screenshots (win-* Windows, aos-* Android, wos-*/web-* web client)
```

## Links

- Mirrors of this repository: GitHub `leadiot/Nas.App`, Gitee `leadiot/nas.app`, GitCode `LeadIOT/Nas.App`
- Online help: http://www.c-nas.net/help.html
- Update source: http://www.c-nas.net/updates/latest.json
- Demo account: `http://demo.c-nas.net` / device code `T10000000010` / password `l8mm0pjmnctft7u2`
- Discussion: QQ group 423358584

## Contributing

Read [AGENTS.md](AGENTS.md) before changing anything: directory conventions, keeping all three i18n files in sync, bumping `DB_VER` with a migration block when the schema or data semantics change, millisecond timestamps everywhere, path conversion only through `sync/paths`, and reusing the list-page skeleton in `main.css` instead of copying it into views. Before committing: `npm run build`, `cargo check`, and `cargo test --lib` whenever sync, paths, time or the database are involved.

## License

This project is licensed under the GNU Affero General Public License v3.0 (AGPL-3.0). See [LICENSE](LICENSE) for details.
