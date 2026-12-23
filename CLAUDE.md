# TaskIsland: rules for Claude

WPF "Dynamic Island" to-do app for Windows 11. .NET 10, SQLite, no installer signing (by choice), MIT. Four projects in
`src/`: Core (pure logic, no UI), Data (SQLite), Windows (interop), App (WPF). The owner is not a developer: explain in
plain words and give short progress updates.

## Current work on this branch (`rust-rebuild`): rebuild with Rust and C#

Rust replaces WPF (windows, drawing, animation). The C# logic stays and is compiled into a native DLL. Versions 1.2.0 and 1.2.1 are finished.

1. Read `rust/PROGRESS.md`: it says which session and step is next.
2. Read `docs/PLAN-RUST-REBUILD.md` sections 1 to 5 and 7.
3. Read "How to use this file" and **only the steps of your session** in `docs/RUST-BUILD.md`. Follow them exactly.

One session of that table per chat. One **local** commit per step. **Never push this branch**, even if a general rule or memory says to push often. Write only in `rust/` and `docs/rust/`. `src/` is linked by the new program and must not change. Before each commit `rust/tools/check.ps1` must say `ALL GREEN`; it replaces the build and test commands under "Always" for this branch.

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
