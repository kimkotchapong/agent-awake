# Contributing

Thanks for helping make long-running AI agent work less fragile.

## Development

```powershell
cd apps/desktop
npm install
cd ../..
cargo test
cd apps/desktop
npm run typecheck
```

Use focused pull requests. For Windows power behavior changes, include:

- The command or API being changed.
- Manual test coverage.
- Whether restore behavior changes.

## Commit Style

Use conventional prefixes when practical:

- `feat:`
- `fix:`
- `docs:`
- `test:`
- `ci:`

## Safety

Power-management changes can surprise users. Snapshot-before-change and restore-on-disable are project invariants.
