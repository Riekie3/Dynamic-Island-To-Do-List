# TaskIsland rebuild (Rust + C#)

Rust makes the windows and draws; the C# logic of `src/` is compiled into `TaskIsland.Brain.dll`.
Plan: `docs/PLAN-RUST-REBUILD.md`. Steps: `docs/RUST-BUILD.md`. Progress: `PROGRESS.md`.

Check everything (formatting, warnings, tests, scenarios):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File rust\tools\check.ps1
```

Add `-Full` to also build the C# solution and run its tests, `-Release` for release builds.
