# Agent Instructions

This repository builds Agent Awake, a small open-source tool that helps developers keep long-running AI agent work alive when a computer would normally sleep.

The target user is a developer running Claude Code, Codex, Cursor, terminal agents, build jobs, or long scripts. The product promise is simple: turn protection on, let work continue, then turn it off and restore what the app changed.

## Project Shape

- `crates/core` owns the OS-neutral state machine, session snapshots, restore flow, status, and doctor report model.
- `crates/windows-power` owns Windows power-plan integration. It is the deepest backend and supports lid-close behavior, hidden OEM power settings, restore, and sleep inhibition.
- `crates/macos-power` owns macOS sleep inhibition through `caffeinate`.
- `crates/linux-power` owns Linux sleep inhibition through `systemd-inhibit`.
- `crates/cli` exposes `agent-awake on`, `off`, `status`, `restore`, and `doctor`.
- `apps/desktop` is the Tauri desktop app and tray experience.
- `docs` contains design notes, platform behavior notes, and manual test checklists.

## Platform Rules

Windows is the best-supported platform. Do not regress hidden lid-action support. Many laptops, including MSI and other Modern Standby machines, hide `LIDACTION` from normal `powercfg /query` output. The Windows backend must continue to read hidden settings with `powercfg /qh` and fall back to GUIDs when aliases are unreliable.

macOS support uses the built-in `caffeinate` command. Do not promise closed-lid behavior works on every Mac. Lid-closed behavior can depend on charger state, external display, hardware model, and macOS clamshell rules.

Linux support targets systemd-logind systems first and uses `systemd-inhibit`. Do not promise every desktop environment handles lid close the same way. Desktop power managers, distro defaults, and hardware firmware can still affect behavior.

## Safety Rules

- Restore only settings that Agent Awake touched.
- Keep persistent OS changes as small as possible.
- Do not edit `/etc/systemd/logind.conf` in v1.
- Do not change Windows registry `Attributes` to unhide power settings.
- Do not disable display sleep when system sleep inhibition is enough.
- Do not claim closed-lid support as stable for macOS or Linux without real laptop hardware test notes.
- If a crash or interrupted session leaves saved state behind, prefer restore over overwriting the snapshot.

## Development Commands

Run these before sending a PR or release candidate:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

For the desktop app:

```bash
cd apps/desktop
npm install
npm run typecheck
npm audit --audit-level=moderate
```

On Windows, also run:

```powershell
cargo run -p agent-awake -- doctor
```

## GitHub Actions Expectations

CI must cover Windows, macOS, and Linux.

Windows should run the full workspace because this is the primary supported platform:

- format check
- clippy with `-D warnings`
- full Rust test suite
- `agent-awake doctor` smoke test
- desktop typecheck
- npm audit

macOS should prove the macOS backend compiles and can see the platform sleep tool:

- Rust tests for core, CLI, and macOS backend
- `command -v caffeinate`
- `agent-awake doctor` smoke test
- unit coverage for the `caffeinate -dimsu` command arguments

Linux should prove the Linux backend compiles and can see systemd inhibition tools:

- Rust tests for core, CLI, and Linux backend
- `command -v systemd-inhibit`
- `systemd-inhibit --version`
- `agent-awake doctor` smoke test
- unit coverage for `idle:sleep:handle-lid-switch`

GitHub Actions gives automated confidence. It does not prove real lid-close behavior because CI and normal VMs do not expose real laptop lid sensors.

## Manual Hardware Test Checklist

Windows laptop:

- Run `agent-awake doctor`.
- Turn Agent Awake on.
- Confirm plugged-in lid close keeps a long terminal task running.
- Confirm battery lid close keeps a long terminal task running.
- Unplug while Agent Awake is on and confirm the task continues.
- Switch the active power plan while on and confirm settings are reapplied.
- Kill the app while on, relaunch, and restore previous settings.
- Turn Agent Awake off and confirm touched settings are restored.

macOS laptop:

- Run `agent-awake doctor`.
- Turn Agent Awake on.
- Start a long task such as `ping 8.8.8.8`.
- Leave the machine idle for at least 5 minutes.
- Optionally test lid close on a real MacBook and record charger, external display, and clamshell conditions.
- Turn Agent Awake off and confirm no Agent Awake `caffeinate` process remains.

Linux laptop:

- Run `agent-awake doctor`.
- Turn Agent Awake on.
- Run `systemd-inhibit --list` and confirm Agent Awake appears.
- Start a long task such as `ping 8.8.8.8`.
- Close the lid for 2-5 minutes on real laptop hardware.
- Turn Agent Awake off and confirm the inhibitor disappears.

## Release Rules

- CI must pass before tagging or publishing a release.
- Windows release notes may claim full lid and sleep protection only after laptop testing passes.
- macOS and Linux release notes should say MVP sleep protection until real hardware reports are collected.
- Add hardware test notes to docs before upgrading any platform support claim.
