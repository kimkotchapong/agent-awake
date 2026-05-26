# macOS and Linux Testing

Agent Awake supports macOS and Linux at MVP level. These platforms do not expose the same lid settings as Windows, so real hardware testing matters.

## macOS

Agent Awake uses:

```bash
caffeinate -dimsu
```

Manual test:

1. Run `agent-awake doctor`.
2. Turn Agent Awake on.
3. Run `ping 8.8.8.8` or a long agent task.
4. Leave the machine idle for 5 minutes.
5. Try closing the lid if your hardware setup allows it.
6. Turn Agent Awake off.
7. Confirm no `caffeinate` process remains.

Closed-lid behavior can depend on charger, external display, and macOS clamshell mode.

## Linux

Agent Awake uses:

```bash
systemd-inhibit --what=idle:sleep:handle-lid-switch --mode=block --who="Agent Awake" --why="Keep AI agent work running" sleep infinity
```

Manual test:

1. Run `agent-awake doctor`.
2. Turn Agent Awake on.
3. Run `systemd-inhibit --list` and confirm Agent Awake appears.
4. Run a long terminal task.
5. Close the lid for 2-5 minutes on a real laptop.
6. Turn Agent Awake off.
7. Confirm the inhibitor disappears from `systemd-inhibit --list`.

Best first targets are Ubuntu and Fedora with systemd-logind.

## VM Notes

VMs are useful for compile tests and checking command behavior. They are not reliable for proving lid-close behavior because most VMs do not expose real laptop lid ACPI events.
