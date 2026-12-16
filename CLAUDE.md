# TaskIsland: rules for Claude

WPF "Dynamic Island" to-do app for Windows 11. .NET 10, SQLite, no installer signing (by choice), MIT. Four projects in
`src/`: Core (pure logic, no UI), Data (SQLite), Windows (interop), App (WPF). The owner is not a developer: explain in
plain words and give short progress updates.

## Current work: version 1.2.0

1. Read `docs/V1.2-PROGRESS.md`: it says which step is next.
2. Read "How to use this file" and the section of the **current phase** in `docs/V1.2-BUILD.md`. Follow it exactly.
3. Background only when needed: `docs/V1.2-PLAN.md` (what and why), `docs/PLAN.md` (sections 6.2, 6.7 and 7.11 are the
   rules for drawing, resources and security software).

One phase per session. One commit and push per step. Stop at the end of the phase.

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
