# Agent Awake

<p align="center">
  <img src="apps/desktop/src-tauri/icons/app-icon-source.png" alt="Agent Awake logo" width="120" />
</p>

Agent Awake keeps your AI agent work running when your Windows laptop would normally go to sleep.

It is built for developers who leave Claude Code, Codex, Cursor, terminal agents, build jobs, or long-running scripts working in the background. Open the app, click one button, and your laptop stops treating a closed lid or unplugged charger as a reason to kill the session.

## The Problem

AI agents can work for 30 minutes, an hour, or all night. Laptops were not designed for that. They were designed to save battery, cool down, and sleep as soon as you stop touching them.

That creates a very annoying failure mode:

1. You start an AI agent task.
2. You close the lid, walk away, or unplug the charger.
3. Windows changes power behavior or goes to sleep.
4. The agent stops halfway through.
5. You come back to a dead run, wasted time, and sometimes wasted tokens.

The tricky part is that Windows power settings are layered. Setting "Do nothing when I close the lid" once is often not enough. Some laptops hide lid settings. Some machines switch behavior when moving from plugged in to battery. OEM tools can also reset or hide parts of the active power plan.

Agent Awake exists for that gap.

## What It Does

When you turn Agent Awake on, it:

- Saves your current lid-close settings before changing anything.
- Sets "close the lid" to "do nothing" for both plugged-in and battery mode.
- Keeps the system awake while the app is running.
- Lets the display turn off normally.
- Re-checks Windows power settings while it runs.
- Restores your original settings when you turn it off.

On laptops where Windows hides the lid setting, Agent Awake reads the hidden power setting instead of giving up. This matters on some MSI, OEM, and Modern Standby laptops.

## What It Feels Like

Turn it on before you leave a long-running agent task.

After that:

- You can close the lid.
- You can unplug the charger.
- The screen can turn off.
- Your terminal, agent, or build job should keep running.

When you are done, turn it off and Agent Awake puts the power settings back.

## Installation

### Option 1: Install the Windows app

Download the latest installer from the [Releases](https://github.com/kimkotchapong/agent-awake/releases) page.

Use one of these:

- `Agent Awake_0.1.0_x64-setup.exe` for the normal installer
- `Agent Awake_0.1.0_x64_en-US.msi` if you prefer MSI

After installing:

1. Open **Agent Awake**.
2. Click **Keep My Work Running**.
3. Leave the app running while your AI agent works.
4. Click **Turn Off** when you want your normal power settings back.

If you close the window, the app hides to the tray instead of quitting. This is intentional. The app needs to keep running to protect the session.

### Option 2: Run from source

Requirements:

- Windows 10 or Windows 11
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

### Quick test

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
- The app is Windows-first right now.
- macOS and Linux support are planned, but not implemented yet.

## How It Works

Agent Awake is a Rust workspace with a small Tauri desktop app.

Main pieces:

- `crates/core` handles snapshots, status, restore behavior, and shared logic.
- `crates/windows-power` talks to Windows power settings.
- `crates/cli` provides the command-line interface.
- `apps/desktop` is the Tauri app with the one-click UI.

On Windows, the app uses `powercfg` and Windows sleep APIs. It also reads hidden lid settings with `powercfg /qh`, which is needed on some real laptops where normal `powercfg /query` does not show the lid-close action.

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
- Auto-start option
- Native Windows power change notifications
- Signed Windows builds
- macOS support with `caffeinate`
- Linux support with `systemd-inhibit`

## License

MIT
