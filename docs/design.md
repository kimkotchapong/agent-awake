# Agent Awake Design

Agent Awake is split into an OS-neutral state machine and platform-specific power backends.

## Architecture

- `crates/core` owns session snapshots, restore behavior, status, doctor report shape, and the `PowerBackend` trait.
- `crates/windows-power` implements the trait for Windows using `powercfg` and Windows sleep inhibition.
- `crates/macos-power` implements sleep inhibition with `caffeinate`.
- `crates/linux-power` implements sleep and lid-switch inhibition with `systemd-inhibit`.
- `crates/cli` exposes direct commands for developers and debugging.
- `apps/desktop` provides the default tray-first experience.

The core rule is simple: snapshot before changing anything, touch only the active scheme, add new snapshots when Windows changes schemes, and restore only values Agent Awake touched.

On macOS and Linux, v0.1 does not edit persistent lid or power configuration. Those platforms keep an inhibitor process alive while Agent Awake is on.

## State

Session state is stored as JSON in the local app data directory:

```json
{
  "active": true,
  "started_at": "2026-05-26T00:00:00Z",
  "touched_schemes": [
    {
      "scheme_guid": "381b4222-f694-41f0-9685-ff5bb260df2e",
      "lid_actions": {
        "ac": 1,
        "dc": 1
      }
    }
  ]
}
```

## Behavior

When enabled, Agent Awake:

- Captures the active power scheme.
- Reads AC and DC lid-close settings.
- Saves the original values if the scheme has not been touched yet.
- Sets both values to `0`, which means `Do nothing`.
- Starts process-scoped sleep inhibition.
- Reapplies settings periodically while the tray app is running.

When disabled, Agent Awake:

- Restores every touched scheme to its saved AC/DC lid values.
- Releases sleep inhibition.
- Clears session state.

## Windows Notes

The first implementation uses `powercfg` because it is transparent and easy to debug. The public backend interface leaves room for direct Win32 Power API calls later.

`SetThreadExecutionState` is process-scoped. This is why the tray app is the primary long-running mode.
