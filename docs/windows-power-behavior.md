# Windows Power Behavior

Windows has multiple layers that can affect long-running agent work:

- Lid-close action.
- AC versus battery settings.
- Active power scheme.
- OEM utilities that switch schemes or overlays.
- Process-scoped sleep requests.

Agent Awake v0.1 protects the main failure path by combining persistent lid-close settings with a running tray process that requests system-awake behavior.

## Lid Close

Windows represents `Do nothing` as setting index `0` for the lid-close action. Agent Awake applies this value to both AC and DC for the active scheme.

Some laptops, including MSI Modern Standby systems, hide the lid-close setting from normal `powercfg /query` output even though the ACPI lid device and setting exist. Agent Awake reads hidden power settings with `powercfg /qh` and falls back to the raw Windows GUIDs for the power-buttons subgroup and lid-close action.

## Power Scheme Changes

When the active scheme changes, the previous lid settings may no longer apply. Agent Awake periodically checks and reapplies safe settings to the active scheme. When it sees a new scheme, it snapshots that scheme before changing it.

## Restore

Restore is intentionally conservative:

- Restore only schemes that were touched.
- Restore only lid-close AC/DC values.
- Clear the state file only after restore commands complete.

## Known Limitations

- CLI `on` is not a daemon. Use the tray app for long-running sleep inhibition.
- Enterprise policies or OEM tools may block or override power settings.
- Hidden lid settings are supported through `powercfg /qh`, but enterprise policy can still prevent writes.
- Native power-setting notifications are planned; v0.1 uses polling as the reliable baseline.
