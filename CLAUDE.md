# TaskIsland: rules for Claude

"Dynamic Island" to-do app for Windows 11. SQLite, no installer signing (by choice), MIT. The owner is not a developer:
explain in plain words and give short progress updates.

## Version 2 (Rust + C#) is the product, on `main`

2.0.0 was released on 2026-12-25. The program people install is built from `rust/` (windows, drawing, animation) plus the
C# logic in `src/` (Core, Data, Windows, and the view models and services of App, linked by `rust/brain`). The WPF screens
in `src/TaskIsland.App` are the 1.x program; 2.0.0 does not use them.

- Before each commit `rust/tools/check.ps1 -Full` must say `ALL GREEN`.
- Release: `rust/tools/release.ps1`, then `rust/tools/upgrade-test.ps1` (run it through `rust/tools/hidden.ps1`).
- History of the rebuild: `rust/PROGRESS.md`, `docs/rust/GATE-B.md`.

## Never

- Remove the see-through island (`AllowsTransparency`) or redesign the look. The "Sileo" restyle was cancelled.
- Touch the owner's real data in `%LOCALAPPDATA%\TaskIsland`, or stop the installed TaskIsland. Tests use the environment
  variable `TASKISLAND_ROOT` with a temporary folder.
- Edit an existing migration in `Migrations.cs`. Add a new one.
- Add a NuGet package, a keyboard or mouse hook, a shell call, or network code (except phase G of the 1.2.0 guide) without
  asking.
- Change an expected value in a test only to make it pass. Say what fails instead.
- Publish a release, upload files to a scanner, or work on the Mac version (branch `mac`, paused) without the owner's OK.
- Force-push or rewrite history.

## Always

- Build and test before every commit: `dotnet build TaskIsland.sln -c Debug --nologo` (0 warnings), then
  `dotnet test TaskIsland.sln --nologo --no-build` (all green).
- UI scripts in `tools/ui-tests/` start the **Debug** build: build first, run one script at a time.
- Report honestly: what was tested, what was not, real numbers. Tick a box only for something that was really done.
- Write files as UTF-8. In Windows PowerShell 5 a script with non-English characters needs a BOM; for long Python code
  write a script file instead of passing it inline.
- If the code and the guide disagree, or the same problem survives three attempts, stop and ask.
