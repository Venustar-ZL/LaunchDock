<div align="center">
  <img src="src-tauri/icons/128x128.png" width="84" height="84" alt="LaunchDock Logo" />
  <h1>LaunchDock</h1>
  <p><strong>Lightweight Visual launchd Manager for macOS User Agents</strong></p>
  <p>
    Inspect, control, debug, and edit <strong>~/Library/LaunchAgents</strong> in one window<br />
    No privileged helpers · Transparent command preview · Lossless plist editor · Built-in Doctor
  </p>
  <p>
    <a href="README.md">简体中文</a> · <strong>English</strong>
  </p>
  <p><a href="#core-capabilities">Capabilities</a> · <a href="#how-it-compares">Comparison</a> · <a href="#first-run">First run</a> · <a href="#building-from-source">Build from source</a></p>
  <p>
    <a href="https://github.com/Venustar-ZL/LaunchDock/actions/workflows/release.yml"><img src="https://github.com/Venustar-ZL/LaunchDock/actions/workflows/release.yml/badge.svg?branch=main" alt="macOS Universal Release" /></a>
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg" alt="License: MIT OR Apache-2.0" /></a>
    <img src="https://img.shields.io/badge/platform-macOS%2013%2B%20Universal-0078D4.svg" alt="Platform: macOS 13+ Universal" />
    <img src="https://img.shields.io/badge/Tauri-v2-24C8DB.svg" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Rust-2021-DEA584.svg" alt="Rust" />
    <img src="https://img.shields.io/badge/React-19-61DAFB.svg" alt="React 19" />
  </p>
</div>

---

## Why LaunchDock?

macOS runs personal scheduled scripts, login items, and keep-alive background tools through `launchd`. Inspecting or fixing them usually means hand-editing XML plists and decoding opaque errors like `Bootstrap failed: 5: Input/output error` or `last exit code = 78: EX_CONFIG` across multiple `launchctl` commands.

**LaunchDock** is the sister project to [StackDock](https://github.com/Venustar-ZL/StackDock), built with the same **Rust + Tauri v2 + React 19** stack and scoped strictly to managing your user agents in `~/Library/LaunchAgents`:

- **No root prompts or private APIs**: Talks strictly to the user `gui/<uid>` domain via `/bin/launchctl` and reads plist files on disk. System `LaunchDaemons` stay out of scope, keeping the app free of privileged helpers.
- **Low-footprint menu bar residency**: Runs no background daemon and no database. While the window is open, the list refreshes every 3 seconds from a single `launchctl print gui/<uid>` call. Closing the window destroys the WebView process, switches the app to `Accessory` mode in the menu bar, and stops polling until you interact with the tray icon.
- **Transparent actions and safe edits**: Every start, stop, load, or disable action previews the exact `launchctl` command before running. Every plist edit shows a unified XML diff and backs up the original file first while preserving unknown keys untouched.

### Measured Footprint

Single-run sample on Apple Silicon (macOS 27.2.1, v0.1.0 release build):

| Metric | Measurement | Notes |
| --- | ---: | --- |
| Release `.app` bundle size | **4.31 MiB** | LTO + `opt-level = "s"` + `strip = true` |
| Rust host memory (`launchdock`) | **32 MiB** | `top` physical footprint (`MEM`), `0.0%` idle CPU |
| WebView renderer (`WebKit.WebContent`) | **96 MiB** | Active only while the main window is open; released on close |

Closing the window releases the WebView process so the tray-resident footprint stays under the 40 MiB idle target.

### How It Compares

LaunchDock focuses strictly on user-level LaunchAgents rather than replacing root-level administration suites.

| Aspect | LaunchDock | Hand-edited plist + `launchctl` | Commercial GUIs (LaunchControl / Lingon) | `crontab` |
| --- | --- | --- | --- | --- |
| Privilege boundary | `~/Library/LaunchAgents` only, zero root prompts | Manual user vs system domain split | Covers system daemons, often requires privileged helper | User schedules only |
| Schedule readability | Plain-language intervals, calendar times, and next run | Mental XML decoding | Full visual editor | 5-field cron syntax |
| Troubleshooting | 10 Doctor checks with 1-click fixes and live log tail | Combining `print`, `plutil`, and `tail` | Comprehensive validation, closed-source paid | No built-in log viewer or exit diagnostics |
| Safe editing | Preserves unknown keys; diff preview + auto backup | Easy to break XML formatting | Validated form editor | Plain text only |
| Footprint & license | Dual MIT / Apache-2.0, 4.31 MiB native bundle | Zero resident overhead, no UI | Native paid app | Timed runs only; no keep-alive or folder watch |

---

## Core Capabilities

### 1. Live Status Aggregation & Plain-Language Schedules
- **Six-tier status view**: Scans `~/Library/LaunchAgents/*.plist` with `mtime + size` caching and merges a single `launchctl print gui/<uid>` snapshot into `Running (PID)`, `Waiting`, `Failed (exit code)`, `Disabled`, `Not Loaded`, and `Invalid`. Handles both macOS 13 (`true / false`) and macOS 14+ (`enabled / disabled`) override tables.
- **Readable schedules**: Translates `StartInterval`, `StartCalendarInterval`, `RunAtLoad`, `KeepAlive`, and `WatchPaths` into plain language and computes next calendar run times (respecting launchd's `Weekday` 0/7 Sunday equivalence and `Day OR Weekday` union semantics).
- **Native macOS workspace**: Master-detail layout, `⌘K` quick search, reverse-DNS label splitting, **System / Light / Dark** appearance switching, and instant **English / 简体中文** localization.

### 2. Transparent Controls & Log Console
- **One-click lifecycle actions**: Run now (`kickstart`), stop (`kill SIGTERM`), restart (`kickstart -k`), load (`bootstrap`), unload (`bootout`), enable, and disable. Commands pass explicit argv arrays to `/bin/launchctl` with zero shell interpolation.
- **Command preview & exit explanations**: Every mutating action opens a copyable command confirmation modal first and translates common failures (`Bootstrap failed: 5`, `78: EX_CONFIG`, `126`, `127`, and signal exits).
- **Bounded log tailing**: View `StandardOutPath` and `StandardErrorPath` in an integrated console (auto-detecting shared streams), tailing the last 64 KiB incrementally every 1.5 seconds with rotation/truncation detection, line numbers, `error / warn` tinting, and keyword filtering.

### 3. Lossless Plist Editor, Backups & Templates
- **Preserves unknown keys**: Patches only form-managed keys on top of the existing `plist::Dictionary` (`Label`, `Program`, `ProgramArguments`, `RunAtLoad`, `KeepAlive`, `StartInterval`, `StartCalendarInterval`, `WorkingDirectory`, `StandardOutPath`, `StandardErrorPath`, `WatchPaths`, `EnvironmentVariables`), leaving all other keys and conditional `KeepAlive` dictionaries intact. Binary plists are detected, backed up verbatim, and clearly flagged before writing XML.
- **Diff preview & backup restore**: Shows a unified diff before every save, writes a timestamped backup under `~/Library/Application Support/LaunchDock/backups` (retaining the latest 20 per job), atomically replaces the plist with `0644` permissions, and supports optional post-save reload plus one-click restore.
- **Four starter templates**: Scheduled Script, Login Item, Keep-Alive Service, and Folder Watcher, with native file/folder pickers, live XML preview, and optional immediate `bootstrap`.

### 4. Built-in Doctor & Menu Bar Extra
- **Ten diagnostic checks**: Invalid plist syntax or missing required keys, overly permissive plist modes, unexpanded `~` paths, missing executables (resolved against launchd's minimal `PATH=/usr/bin:/bin:/usr/sbin:/sbin` with Homebrew hints), missing `+x` bit, `com.apple.quarantine` attributes, missing log parent directories, `penalty box` restart loops, enabled-but-not-loaded jobs, and loaded path or filename mismatches.
- **Confirmed one-click fixes**: Runs `chmod +x`, `chmod 0644`, quarantine removal, `~` expansion with backup, `mkdir -p`, or `bootstrap` / `bootout` / reload only after command confirmation.
- **Menu bar integration**: Pin favorite jobs for quick status and start/stop/restart actions, surface failed job counts, and jump directly to a failing job in the main window.

---

## First Run

1. Open **LaunchDock** to list all agents in `~/Library/LaunchAgents`; the app selects a healthy job first when available.
2. Switch to **Logs** for live output, or use the top toolbar to run, restart, or unload a job after reviewing the exact `launchctl` command.
3. Open **Doctor** from the sidebar footer to inspect configuration or runtime issues and apply guided fixes.
4. Use **New Job** or the **Edit** tab to create or modify agents with diff previews and automatic backups. Close the window (`⌘W` or red button) to stay resident in the menu bar; press `⌘Q` or choose Quit from the menu bar to exit completely.

---

## Scope & Platform Support

- **Requirements**: macOS 13 (Ventura) or later, Apple Silicon or Intel (Universal).
- **Packaging**: [.github/workflows/release.yml](.github/workflows/release.yml) builds a Universal `.app.zip` and `.dmg` on `v*` tags or manual dispatch with ad-hoc signing and `SHA256SUMS.txt`. Apple notarization is not enabled for v0.1.0.
- **Out of scope**: System `LaunchDaemons`, other users' agents, privileged helpers, cron migration, remote hosts, and cloud sync.

---

## Building from Source

### Prerequisites
- **macOS**: 13+ with Xcode Command Line Tools
- **Rust**: `stable` toolchain (`rust-version = "1.80"`)
- **Node.js & pnpm**: Node.js 22+ and pnpm 10+

### Commands

```bash
# 1. Install frontend dependencies and build static assets
pnpm install
pnpm build

# 2. Run offline Rust unit tests (does not touch your LaunchAgents)
cargo test --manifest-path src-tauri/Cargo.toml

# 3. Optional: run the read-only live macOS smoke test against ~/Library/LaunchAgents
cargo test --manifest-path src-tauri/Cargo.toml live_macos_smoke_scan -- --ignored --nocapture

# 4. Launch desktop dev mode with hot reload
pnpm tauri dev

# 5. Build a release .app bundle (src-tauri/target/release/bundle/macos/LaunchDock.app)
pnpm tauri build --bundles app
```

---

## Directory Structure

```text
LaunchDock/
├── README.md / README_en.md        # Chinese and English documentation
├── LICENSE-MIT / LICENSE-APACHE    # Dual MIT OR Apache-2.0 license
├── .github/workflows/release.yml   # macOS Universal build, ad-hoc signing, SHA256 release workflow
├── src-tauri/                      # Rust desktop backend (pure Tauri IPC, no background daemon)
│   ├── Cargo.toml                  # Release size profile (LTO + strip + opt-level="s")
│   ├── tauri.conf.json             # Window, icons, and macOS bundle config
│   ├── capabilities/default.json   # Minimal Tauri v2 capability permissions
│   ├── icons/                      # macOS .icns and menu bar template icons
│   └── src/
│       ├── main.rs                 # Application entry point
│       ├── lib.rs                  # Window-destroy residency, Accessory policy, native app menu
│       ├── commands.rs             # Async Tauri IPC command handlers
│       ├── service.rs              # mtime-cached plist scanner and status aggregator
│       ├── tray.rs                 # Menu bar tray, fingerprint diffing, and quick controls
│       └── core/                   # UI-free Rust core modules
│           ├── models.rs           # Shared IPC structs and enums
│           ├── launchctl.rs        # launchctl parsing, action preview, execution, exit explanations
│           ├── plist_store.rs      # Plist loader, lossless dictionary patcher, diff, backup, atomic write
│           ├── schedule.rs         # Plain-language schedule formatting and calendar next-run solver
│           ├── logs.rs             # Bounded stdout / stderr tailing and rotation detection
│           ├── templates.rs        # Four job templates and label validation
│           ├── doctor.rs           # Ten diagnostic rules and confirmed fix actions
│           └── prefs.rs            # Pinned jobs and locale JSON preferences
└── src/                            # React 19 + TypeScript + Vite 6 + Tailwind v4
    ├── App.tsx                     # Master-detail shell, 3s open-window polling, theme and locale switch
    ├── api.ts / types.ts / i18n.ts / utils.ts
    └── components/                 # OverviewTab / LogsTab / EditTab / DoctorView / NewJobModal / CommandPreviewModal / ui
```

---

## License

Dual-licensed under either **[MIT](LICENSE-MIT)** or **[Apache-2.0](LICENSE-APACHE)** at your option:

- Copyright © 2026 [Venustar-ZL](https://github.com/Venustar-ZL)
- Sister project: [StackDock](https://github.com/Venustar-ZL/StackDock) (lightweight desktop service dock for local full-stack development)
- Issues and pull requests are welcome.
