# Manual Test Matrix

Run these on Windows 10 and Windows 11 laptops before a public release.

## CLI

- `agent-awake doctor` prints OS, active scheme, lid actions, and warnings.
- On laptops where lid settings are hidden, `agent-awake doctor` reports `Lid action hidden: true` and still prints AC/DC lid values.
- `agent-awake on` creates a state file and sets AC/DC lid actions to `0`.
- `agent-awake status` reports `ON`.
- `agent-awake off` restores original lid actions and clears state.
- `agent-awake restore` is safe to run when state is missing.

## Tray

- Launch app; tray icon appears.
- Toggle Agent Safe Mode on from tray.
- Status window reports `On`.
- Toggle off; original settings are restored.
- Quit while on; settings are restored before exit.

## Laptop Behavior

- Plugged in, turn on, close lid: terminal job continues.
- On battery, turn on, close lid: terminal job continues.
- Turn on while plugged in, unplug charger: terminal job continues.
- Switch Windows power plan while on: lid action is reapplied within 15 seconds.
- Kill the app from Task Manager while on, relaunch, run restore: original settings return.
- Let display turn off while on: terminal job continues.

## Regression Checks

- Repeated `on` calls do not duplicate snapshots.
- New scheme snapshots preserve that scheme's original AC/DC values.
- Restore does not modify schemes that Agent Awake never touched.
