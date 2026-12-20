# LaunchDock

A lightweight visual launchd manager for macOS — see, start, stop and debug
your LaunchAgents without touching plist files or memorizing `launchctl`.

> Status: MVP implemented (v0.1.0). The design lives in
> [docs/DESIGN.md](docs/DESIGN.md).

## Why

macOS runs your background scripts through launchd, but inspecting them means
hand-editing XML plists and decoding `launchctl` output like
`Bootstrap failed: 5: Input/output error`. LaunchDock shows every user job in
one window: whether it is running, waiting, failed or not loaded, why it
failed, and its logs — with one-click start, stop, load and unload.

## Planned features

- List all user LaunchAgents (`~/Library/LaunchAgents`) with live status:
  running (PID), waiting, failed (last exit code), disabled, not loaded.
- Plain-language schedules: `StartInterval 3600` reads as "every hour",
  calendar intervals read as "Mondays at 09:30", with next run times.
- Start, stop, restart, load, unload, enable and disable jobs in one click.
- Log viewer for each job's stdout/stderr files.
- Form-based editor for common keys (program, arguments, interval, calendar,
  run at login, keep alive, log paths) with a diff preview and automatic
  backup before every save; unknown keys are preserved.
- Doctor checks for common failure causes: missing or non-executable program,
  quarantined binary, unexpanded `~`, wrong permissions, missing log folder,
  restart loops, enabled-but-not-loaded jobs.
- Menu-bar extra for pinned jobs and failure badges.
- Low idle footprint: native Rust core, no background daemon of its own.

Out of scope for now: system LaunchDaemons and other users' agents (they need
root), which keeps the app free of privileged helpers.

## Tech

- Rust + [Tauri v2](https://tauri.app) (same stack as
  [StackDock](https://github.com/Venustar-ZL/StackDock))
- Reads launchd state via `launchctl print` and plist files on disk;
  no private APIs.

## Requirements

- macOS 13 or later, Apple Silicon or Intel.

## Development

```bash
pnpm install
pnpm tauri dev
```

Run tests and build a macOS `.app` bundle:

```bash
cargo test --manifest-path src-tauri/Cargo.toml
pnpm build
pnpm tauri build --bundles app
```

## License

Licensed under either of [MIT](LICENSE-MIT) or
[Apache License, Version 2.0](LICENSE-APACHE), at your option.
