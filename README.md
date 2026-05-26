# Agent Awake

<p align="center">
  <img src="apps/desktop/src-tauri/icons/app-icon-source.png" alt="Agent Awake logo" width="120" />
</p>

Agent Awake keeps your AI agent work running when your laptop would normally go to sleep.

It is built for developers who leave Claude Code, Codex, Cursor, terminal agents, build jobs, or long-running scripts working in the background. Open the app, click one button, and your computer stops treating idle time as a reason to kill the session.

## The Problem

AI agents can work for 30 minutes, an hour, or all night. Laptops were not designed for that. They were designed to save battery, cool down, and sleep as soon as you stop touching them.

That creates a very annoying failure mode:

1. You start an AI agent task.
2. You close the lid, walk away, or unplug the charger.
3. Windows changes power behavior or goes to sleep.
4. The agent stops halfway through.
5. You come back to a dead run, wasted time, and sometimes wasted tokens.

The tricky part is that every OS handles this differently. Windows has power plans and hidden lid settings. macOS has `caffeinate` and clamshell rules. Linux often has `systemd-logind`, but desktop environments can still add their own behavior.

Agent Awake exists for that gap.

## What It Does

When you turn Agent Awake on, it:

- Saves your current lid-close settings before changing anything.
- Sets "close the lid" to "do nothing" for both plugged-in and battery mode.
- Keeps the system awake while the app is running.
- Lets the display turn off normally.
- Re-checks Windows power settings while it runs.
- Restores your original settings when you turn it off.

Windows has the deepest support right now: lid-close settings, hidden OEM settings, restore, and system sleep protection. macOS and Linux use the OS sleep-inhibition tools first, without editing persistent system config files.

## Platform Support

| Platform | Status | How it works | Closed-lid note |
| --- | --- | --- | --- |
| Windows | Best supported | Uses Windows power settings and sleep APIs | Sets lid close to "do nothing" while on, then restores it |
| macOS | MVP support | Runs `caffeinate -dimsu` while on | Closed-lid behavior depends on charger, external display, and macOS clamshell rules |
| Linux | MVP support | Runs `systemd-inhibit` while on | Best on systemd-logind distros; desktop settings may still matter |

## What It Feels Like

Turn it on before you leave a long-running agent task.

On Windows, after that:

- You can close the lid.
- You can unplug the charger.
- The screen can turn off.
- Your terminal, agent, or build job should keep running.

On macOS and Linux, Agent Awake keeps the system awake while the app runs. Closed-lid testing still needs real hardware because VMs usually do not expose real laptop lid events.

When you are done, turn it off and Agent Awake puts the power settings back.

## Installation

### Option 1: Install the Windows app

Download the latest Windows installer from the [Releases](https://github.com/kimkotchapong/agent-awake/releases) page.

Use one of these:

- `Agent Awake_0.1.0_x64-setup.exe` for the normal installer
- `Agent Awake_0.1.0_x64_en-US.msi` if you prefer MSI

After installing:

1. Open **Agent Awake**.
2. Click **Keep My Work Running**.
3. Leave the app running while your AI agent works.
4. Click **Turn Off** when you want your normal power settings back.

If you close the window, the app hides to the tray instead of quitting. This is intentional. The app needs to keep running to protect the session.

macOS and Linux installers are not published yet. For now, run from source on those platforms.

### Option 2: Run from source

Requirements:

- Windows 10/11, macOS, or a systemd-based Linux distro
- Rust stable
- Node.js 20 or newer

```powershell
git clone https://github.com/kimkotchapong/agent-awake.git
cd agent-awake

cd apps/desktop
npm install
cd ../..

cargo test --workspace
cargo run -p agent-awake -- doctor
```

Run the desktop app in development:

```powershell
cd apps/desktop
npm run dev
```

Build the Windows installers:

```powershell
cd apps/desktop
npm run build
```

The installers will be written under:

```text
target/release/bundle/
```

## How To Use

### Normal app flow

1. Start your AI agent or long-running terminal task.
2. Open Agent Awake.
3. Click **Keep My Work Running**.
4. Close the lid or unplug if you need to.
5. Come back later and check the agent output.
6. Click **Turn Off** when finished.

### Quick test on Windows

If you want to test it with something simple, run this in a terminal:

```powershell
ping 8.8.8.8 -t
```

Then:

1. Turn Agent Awake on.
2. Unplug the charger.
3. Close the lid for a few minutes.
4. Open the laptop again.

If the ping kept going, the laptop stayed awake.

### Quick test on macOS

```bash
cargo run -p agent-awake -- doctor
cargo run -p agent-awake -- on
```

In another terminal:

```bash
ping 8.8.8.8
```

Leave the Mac idle for a few minutes. Closed-lid behavior depends on the MacBook, charger, external display, and clamshell rules.

Turn it off:

```bash
cargo run -p agent-awake -- off
```

### Quick test on Linux

```bash
cargo run -p agent-awake -- doctor
cargo run -p agent-awake -- on
```

Check that the inhibitor exists:

```bash
systemd-inhibit --list
```

Turn it off:

```bash
cargo run -p agent-awake -- off
```

## CLI

Agent Awake also includes a CLI. It is useful for debugging and scripting.

```powershell
cargo run -p agent-awake -- doctor
cargo run -p agent-awake -- on
cargo run -p agent-awake -- status
cargo run -p agent-awake -- off
cargo run -p agent-awake -- restore
```

For long-running protection, use the desktop app. Windows sleep prevention is tied to a running process, so the app should stay open in the background.
On macOS and Linux, the CLI starts an inhibitor process only for the current command session. The desktop app is still the better long-running path once packaged for those platforms.

## Commands Explained

- `doctor` checks whether Agent Awake can read your laptop power settings.
- `on` saves current settings and turns stay-awake mode on.
- `status` shows whether Agent Awake is currently active.
- `off` restores your saved settings and turns stay-awake mode off.
- `restore` tries to put saved settings back if a previous session was interrupted.

## Safety

Agent Awake changes local Windows power settings while it is on. It saves the original values first and restores only the settings it touched.

A few honest notes:

- Running a laptop while closed can affect heat. Put it somewhere with airflow.
- Some company-managed machines may block power setting changes.
- Windows is the most complete platform right now.
- macOS and Linux support are MVP-level and need more real laptop testing.

## How It Works

Agent Awake is a Rust workspace with a small Tauri desktop app.

Main pieces:

- `crates/core` handles snapshots, status, restore behavior, and shared logic.
- `crates/windows-power` talks to Windows power settings.
- `crates/cli` provides the command-line interface.
- `apps/desktop` is the Tauri app with the one-click UI.

On Windows, the app uses `powercfg` and Windows sleep APIs. It also reads hidden lid settings with `powercfg /qh`, which is needed on some real laptops where normal `powercfg /query` does not show the lid-close action.

On macOS, it runs `caffeinate -dimsu` while protection is on.

On Linux, it runs:

```bash
systemd-inhibit --what=idle:sleep:handle-lid-switch --mode=block --who="Agent Awake" --why="Keep AI agent work running" sleep infinity
```

## Development

Run checks:

```powershell
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

cd apps/desktop
npm run typecheck
npm audit --audit-level=moderate
```

Build:

```powershell
cd apps/desktop
npm run build
```

## Roadmap

- Better small-size app icon
- macOS and Linux packaged releases
- Real MacBook and Linux laptop test reports
- Auto-start option
- Native Windows power change notifications
- Signed Windows builds

## License

MIT
