# Songguo (Nas.Net) Client

[![AtomGit G-Star](https://atomgit.com/LeadIOT/Nas.App/star/new_badge.svg)](https://atomgit.com/LeadIOT/Nas.App)

English | [简体中文](README.md)

Songguo (Nas.Net) is a cross-platform private cloud storage application for individuals, families and small teams. It runs directly on hardware you already own — an idle computer, a NAS, any available machine — turning it into a data sync and backup center that you fully control. All data is transferred and stored over your local network; nothing passes through a third-party cloud.

This repository is its **unified client**: one codebase, one Rust core and one Vue frontend, compiled into desktop apps for Windows and Linux plus a mobile app for Android. All targets talk to the same Nas.Net server and provide remote file browsing, two-way sync, a recycle bin, notes / tasks and media preview.

## Platform support

| Platform | Form | Package | Status |
| --- | --- | --- | --- |
| Windows x86_64 | Desktop | NSIS `*-setup.exe` + portable `*-portable.zip` | Released, built in CI |
| Linux x86_64 | Desktop | `.deb` + `.AppImage` + portable `*-portable.zip` | Built in CI |
| Android | Mobile | Universal APK + AAB + per-ABI APKs | Built in CI on tags (arm64-v8a / armeabi-v7a / x86 / x86_64); debugging below |
| iOS | Mobile | IPA | Not supported yet |

Both desktop platforms share the same interface and interactions, differing only in package format and system integration. Mobile has its own layouts and navigation and does not reuse desktop components.

## Download

Release packages are built in CI on tags and mirrored to each platform's Releases. In mainland China, AtomGit is recommended:

- **AtomGit Releases** (recommended): <https://atomgit.com/LeadIOT/Nas.App/releases>
- Other mirrors: GitHub Releases, Gitee Releases
- Auto-update fetches its manifest from <http://www.c-nas.net/updates/latest.json>, with package URLs pointing at AtomGit attachments

## One codebase, many platforms

```
                  One server protocol / one config and data model
                                  │
                    Shared core (Rust, src-tauri/src)
                commands / api / db / sync / config /
                session / logger / secret / local_fs
                                  │
        ┌─────────────────────────┴─────────────────────────┐
        │                                                   │
  Windows / Linux (cfg desktop)                     Android (cfg mobile)
  DesktopLayout + desktopNav.js                     MobileLayout + mobileNav.js
  Tabs, tray, autostart, auto-update                Single back stack, host bar, notice bar
  ScTable / ScFullscreenDialog                      ScSwipeRow / ScLoadMore / ScScanner
  WebView2 / WebKitGTK                              Android media/contacts/SMS/storage bridges
        │                                                   │
   NSIS / deb / AppImage                            APK / AAB (per ABI)
```

- **Shared layer**: the Tauri commands, server protocol wrappers, SQLite schema and sync engine, three-language i18n messages, the `sc-*` component library, `api/` and `composables/`, and cross-platform page state (`views/common/`) are a single copy of the code. `pageKeys.js` is the only source of truth for page keys; the two navigation tables are independent, and `navigate.js` resolves a target per platform.
- **Platform layer**: desktop and mobile each have their own `layouts/`, navigation tables and `views/{desktop,mobile}/`, with `cfg(desktop)` / `cfg(mobile)` for backend conditionals. Platform-specific features (desktop tabs and tray, mobile QR binding and permissions) live only in their own implementations.
- **Config differences**: on desktop the data directory resolves as `--app-data` > `NAS_DATA_DIR` > `data` under the launch directory, with multi-instance support; mobile uses the app sandbox instead. Development / release mode comes from `runtime.js` reading the backend `runtime_info`, and can drive different UI and menu entries. Debug mode is a separate user toggle (tap the version five times) available in either mode.

## Features

- **Device binding**: enter service address, device code and device password manually; scan the LAN to discover the server address (port 9999 by default, configurable); on mobile you can scan a QR code (from a screenshot or an image file); a built-in demo account gives a one-click trial; terms of service and privacy policy must be accepted before binding and are readable offline.
- **Server address change**: after login you can scan the LAN or switch the server address in settings (mobile "Mine"); keeping the same server across an IP change preserves the login credentials, while switching to a different server prompts a re-bind.
- **Remote spaces**: browse device, public and private spaces, with the space name as the first breadcrumb; search, recycle bin restore / permanent delete, and per-column visibility and sorting.
- **Two-way sync**: map several remote directories to local folders, with a background scheduler, local filesystem watching, chunked transfers, retries, sync logs and whole-file checksum verification. Each folder keeps an ordered Git-ignore-style rule list that takes effect immediately and is backed up to the server for restore on another device. Mobile adds camera backup and a "WiFi only" gate.
- **Media and text**: images, audio and video stream straight from the server without downloading; text, image, audio, video, office and archive libraries are browsable by category; unknown types can be handed to the system default application (desktop).
- **Photo library**: all photos, months, tags, custom albums and face groups, with server-side WebP thumbnails, photo details (capture time, location, EXIF, auto tags), add/remove from albums, batch soft delete, set as wallpaper and sharing; details link into city and person filters.
- **File tags and remarks**: tag and annotate files in device, public, private and recycle-bin spaces (metadata only, originals untouched); tags and remarks use separate menus and dialogs, with batch tagging and tag dictionary management; users can maintain the "extension → file type" mapping with an offline snapshot.

- **Notes and tasks**: notes support plain text, rich text (HTML) and Markdown; GTD tasks support priority, reminder time and completion state, both synced with the server.
- **Utilities**: contacts, SMS messages and TOTP authenticators managed locally and synced, with import and export (mobile reads through system bridges).
- **Platform-specific**: desktop has tabs, a system tray, autostart, auto-update and developer tools; mobile has QR binding, the all-files access prompt, and camera / storage bridges.
- **Interface**: light / dark / follow-system themes, Simplified Chinese, Traditional Chinese and English, with a unified `sc-*` component system across both platforms.

## Screenshots

The shots below come from the Windows and Android clients; Linux shares the desktop interface with Windows, so no separate gallery is listed. `wos-*` and `web-*` show the web client, for reference only. Full gallery: [screenshots](screenshots).

### Windows / Linux (desktop)

| | | |
| :---: | :---: | :---: |
| ![Device binding](screenshots/win-11-bind.png) | ![Home](screenshots/win-20-home.png) | ![Sync](screenshots/win-30-sync.png) |
| ![Local files](screenshots/win-33-files.png) | ![Remote spaces](screenshots/win-41-devices.png) | ![Recycle bin](screenshots/win-44-trash.png) |
| ![Notes](screenshots/win-67-notes.png) | ![Tasks](screenshots/win-68-gtd.png) | ![Authenticator](screenshots/win-69-otp.png) |

### Android (mobile)

| | | |
| :---: | :---: | :---: |
| ![Device binding](screenshots/aos-12-bind.png) | ![Home](screenshots/aos-20-home.png) | ![Local files](screenshots/aos-33-files.png) |
| ![Remote spaces](screenshots/aos-40-remote.png) | ![Notes](screenshots/aos-67-notes.png) | ![Tasks](screenshots/aos-68-gtd.png) |
| ![Image preview](screenshots/aos-72-image.png) | ![Video playback](screenshots/aos-74-video.png) | ![About](screenshots/aos-52-about.png) |

## Tech stack

- **Frontend**: Vue 3 (`<script setup>` + Composition API) + Vite, no third-party UI framework, a self-built `sc-*` component system.
- **Backend**: Tauri 2 + Rust (edition 2024), SQLite + SeaORM, with a background per-directory sync engine.
- **Cross-platform**: Tauri 2 `cfg(desktop)` / `cfg(mobile)` conditionals; WebView2 (Windows) / WebKitGTK (Linux) on desktop and Android WebView on mobile. Tauri cannot cross-compile — one platform needs one machine.

## Requirements

- Node.js 20.19+ or 22.12+ (required by Vite 8)
- Rust stable (for the `tauri` 2.12 toolchain)
- Platform dependencies:
  - **Windows**: Microsoft Visual C++ Build Tools, WebView2 runtime (preinstalled on Windows 11)
  - **Linux**: `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
  - **Android**: Android SDK (with NDK) and a JDK (Android Studio's bundled JBR works), plus the `aarch64-linux-android` / `x86_64-linux-android` Rust targets

## Quick start

Desktop (Windows / Linux):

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

There is no linter or frontend test runner, and `vite build` will not catch undefined variables (a missing `ref` import, for example). Verify view changes in `npm run tauri dev`. See the next section for Android startup.

## Android debugging

The Android project lives in `src-tauri/gen/android`. For day-to-day debugging use the Tauri CLI directly: it starts the frontend dev server from `devUrl`, builds a debug APK through Gradle, forwards the port with `adb reverse`, installs and launches — frontend changes hot-reload:

```powershell
# with one device (physical or emulator) connected
npm run tauri android dev

# with several devices, pass the adb device name as the first argument
npm run tauri android dev emulator-5554
```

The CLI builds for the connected device's ABI and has no option to pick a target manually. Before the first run, set `ANDROID_HOME` and `JAVA_HOME`, install the Android SDK / NDK, and run `rustup target add aarch64-linux-android x86_64-linux-android` (covering physical devices and emulators). On a fresh clone, run `npm run tauri android init` once to generate the gitignored Gradle config files. Bind with an Android terminal code (types=50).

On first launch the app opens the system settings page and asks for "All files access" (Android 11+; storage read/write on older versions). Syncing and the local folder picker require this permission.

Debugging:

- **WebView / frontend**: debug builds enable WebView remote debugging — open `chrome://inspect/#devices` (or `edge://inspect`) on the desktop and inspect the `com.scm.nas` WebView. Frontend changes hot-reload through Vite.
- **Rust logs**: `adb logcat -s RustStdoutStderr Tauri`; sync logs are also written inside the app sandbox and can be read with `adb shell run-as com.scm.nas cat files/logs/nas-YYYY-MM-DD.log`.
- **Rust changes**: the CLI watches Rust files and rebuilds / reinstalls automatically; restart the process manually if a changed command does not take effect.

`scripts/build-android-debug.ps1` is a legacy optional packaging script that bypasses the Tauri CLI: it compiles the Rust library by hand, copies it into `jniLibs`, skips Gradle's `rustBuild` task and packages a single ABI (`arm64-v8a` / `x86_64`), with `-Strip` to shrink the APK, `-GradleInitScript` for a dependency mirror and `-SkipInstall` to build only. The CLI is the normal path; use this script only when you need precise control over the NDK toolchain or Gradle dependency downloads are restricted.

## Building and releasing

```powershell
npm run build:release          # Windows (NSIS)
npm run build:release:linux    # Linux (deb + AppImage, needs a machine with WebKitGTK)
.\scripts\pack.ps1             # One-shot packaging for the current platform: installers + portable + SHA256 + manifest
```

`scripts/pack.ps1` is the packaging script shared by local builds and CI: it detects the host platform (Tauri cannot cross-compile, so passing another platform fails), picks the matching `tauri.*.release.conf.json`, collects platform-specific installers / updater bundles / `.sig` files, builds a portable `*-portable.zip` (extract and run, no installer, no auto-update), and emits a `.sha256` per release file plus a `*.manifest.json` inventory. Output defaults to `artifacts/`; use `-OutputDir` to override and `-SkipBuild` to repackage existing artifacts. See the bundled `readme.txt` for details on each package.

A pull request against `master` triggers `.github/workflows/release.yml` for the frontend build and Rust unit tests (no packaging or publishing). Pushing a `vX.Y.Z` tag additionally builds Windows x86_64 and Linux x86_64 on two runners in parallel (one platform per machine), plus Android universal APK / AAB and per-ABI APKs separately. `scripts/gen-latest-json.mjs` collects the desktop artifacts and their `.sig` files into `latest.json`, and all installers, portable bundles and checksums are attached to a GitHub Release and then mirrored to AtomGit / Gitee.

Android release builds are signed in CI: configure the repository secrets `ANDROID_KEY_BASE64` (base64 of the upload keystore), `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD`. For local release builds, generate a keystore as described in the Tauri docs, write `src-tauri/gen/android/keystore.properties`, then run `npm run tauri android build`; without that file the output is unsigned. **Android does not take part in auto-updates** — distribute the APK / AAB manually.

Desktop auto-update needs `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` as repository secrets — one minisign key signs every platform, and its public key is embedded in `tauri.conf.json`. Set `TAURI_SIGNING_PRIVATE_KEY` to the complete `.key` file (both lines, including the `untrusted comment: …` line) or its base64; pasting only the second line makes the build fail with `Missing comment in secret key`. Leave the password secret empty if the key has none. The tag version must match `version` in `src-tauri/tauri.conf.json`.

After a release you still need to upload `latest.json` and the installers to the update source at `http://www.c-nas.net/updates/` before desktop clients see the new version.

## Data directory and multiple instances (desktop)

The data directory is resolved in this order: `--app-data <path>`, then the `NAS_DATA_DIR` environment variable, then `data` inside the directory you launched from. `nas.db`, `info.json`, `config.json`, `logs/` and `backup/` (database migration backups) all live there, and `data/instance.lock` is held exclusively so only one instance can use a given directory. Launching from different directories therefore gives you independent accounts and sync states. Mobile has no reliable working directory and uses the app sandbox instead.

```powershell
Nas.Net.exe --app-data D:\nas-a
Nas.Net.exe --app-data D:\nas-b
```

Three environment variables affect startup: `NAS_ENV` (`development` / `production`, selecting the runtime mode and default log level), `NAS_LOG_LEVEL` (an explicit level that takes priority over the debug toggle), and `NAS_DATA_DIR` (see above). Debug mode is independent of runtime mode and can be enabled in either.

## Repository layout

```
src/                    Vue 3 frontend (shared base for desktop and mobile)
  api/                  Tauri invoke wrappers grouped by feature (index.js re-exports all)
  views/desktop/        desktop tabs: home/ local/ remote/ doc/ editor/ search/ viewer/ settings/ about/ login/ app/
  views/mobile/         mobile pages: home/ local/ remote/ doc/ editor/ search/ viewer/ profiles/ settings/ about/ login/ app/
  views/common/         shared preview state, app detail, quick entries
  components/           sc components (ScPage / ScTable / ScSwipeRow / ScDialog, etc.)
  composables/          useTable, useRemoteExplorer, useColumnSettings, useSwipe, useGlobalNotices, etc.
  layouts/              DesktopLayout (desktop), MobileLayout (mobile)
  i18n/messages/        flat zh-CN / zh-TW / en keys grouped by namespace
  pageKeys.js           single source of truth for all page keys
  desktopNav.js/mobileNav.js  independent page registries for the two platforms
  navigate.js           resolves a target per platform: desktop tabs, mobile back stack
  runtime.js/debug.js   runtime mode detection and config / independent debug toggle
  styles/main.css       theme variables, global controls, shared list-page skeleton
src-tauri/src/          Rust backend (shared core for all platforms)
  commands/             #[tauri::command] functions grouped by feature
  api/                  Nas.Net HTTP protocol (envelope, tokens, endpoints) grouped by feature
  db/                   SeaORM entities, schema, versioned migrations
  sync/                 sync engine: scheduler, watcher, upload/download, chunks, paths, filters, logs
  plugins/              Android media / contacts / SMS / storage / network bridges
  startup.rs            environment detection, data directory resolution and single-instance lock
  state.rs/config.rs/session.rs/local_fs.rs/logger.rs/error.rs  infrastructure
docs/spec/              per-phase requirements and task docs (p3 remote file ops ... p9 GTD sync, sync-rules filtering)
scripts/                release and Android build helpers
screenshots/            UI screenshots (win-* Windows, aos-* Android, wos-*/web-* web client)
```

## Links

- **AtomGit (recommended)**: <https://atomgit.com/LeadIOT/Nas.App>
- Downloads (AtomGit Releases): <https://atomgit.com/LeadIOT/Nas.App/releases>
- Other mirrors: GitHub `leadiot/Nas.App`, Gitee `leadiot/nas.app` (AtomGit was formerly GitCode, same platform)
- Demo account: `http://demo.c-nas.net` / device code `T10000000010` / password `l8mm0pjmnctft7u2`
- Discussion: QQ group 423358584

## Contributing

Read [AGENTS.md](AGENTS.md) before changing anything: directory conventions, keeping all three i18n files in sync, bumping `DB_VER` with a migration block when the schema changes, millisecond timestamps everywhere, path conversion only through `sync/paths`, and reusing the list-page skeleton in `main.css` instead of copying it into views. Register new pages on both desktop and mobile, and keep platform-specific features out of the other platform's components. Before committing: `npm run build`, `cargo check`, and `cargo test --lib` whenever sync, paths, time or the database are involved.

## License

This project is licensed under the GNU Affero General Public License v3.0 (AGPL-3.0). See [LICENSE](LICENSE) for details.
