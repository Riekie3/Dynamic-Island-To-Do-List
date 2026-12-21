# Plan: rebuild TaskIsland in Rust

Status: **planned, not started.** Written 2026-12-22 against `main` at `bf51c5a` (version 1.2.1, C# / .NET 10 / WPF).

The build is done step by step by an AI coding agent ("the executor"; the owner uses **Gemini Neon**). The result is reviewed afterwards with Claude Opus 5.5. Organised like the GlassFolders rebuild, which worked this way.

**How to read this file.** Each session: sections 1 to 5, then only the phase you are working on. Sections 6 and 12 to 15 are for looking things up. Each rule is written once.

**Who wins when things disagree.** About behaviour and looks: the C# source wins over this plan. About process (branch, folders, what may be touched): this plan wins.

---

## 1. Goal

A native Rust TaskIsland that looks, moves and behaves the same as version 1.2.1, opens the same data, and uses much less memory.

| Measure (Release build, panel closed) | C# 1.2.1 | Rust target |
|---|---|---|
| Private memory at rest | about 48 MB | under 15 MB |
| Private memory, panel open, 7 tasks | not measured | under 30 MB |
| Private memory growth after 200 open/close cycles | not measured for 1.2.1 | under 3 MB |
| Working set at rest | about 115 MB | under 40 MB |
| CPU at rest (5 min, same options, both apps side by side) | measure in R10.4 | not higher than C# |
| Start to visible pill | 0.78 to 0.86 s (version 1.0) | under 0.4 s |
| Installed size | 160 MB | under 10 MB |
| Installer | 53.5 MB | under 6 MB |

**Already proven** (small throw-away tests on this PC, 2026-12-22, Rust 1.100.1):

| Question | Result |
|---|---|
| See-through 452 × 600 window, shape animation, 14 rows of text | 6.2 MB private at rest, 12 MB open, about 60 frames a second, 1.1 ms average per frame, 0 % CPU at rest |
| Click on the clear area next to the island | goes to the window underneath |
| Screen-reader names on such a window | button, check box and "press" all work through UI Automation |
| `rusqlite` with built-in SQLite | builds in 26 s, opens the 1.1.0 test database, online backup works |
| Slint (a ready-made UI toolkit) | **rejected**: clicks on the clear area do not pass through in any of its 4 modes |

Not proven yet: the final look next to the C# app, multi-line text editing, and behaviour on a second monitor or after sleep.

**Not part of this work**
- New features or a new look. Write ideas in `rust/PROGRESS.md` under "Ideas for later".
- Replacing the C# app. The owner and Opus decide that after Gate B (section 16).
- The Mac version (branch `mac`).

---

## 2. Hard rules

1. **Local branch only.** Work on `rust-rebuild`. Commit after every step. **Never push**, never merge, never touch `main` or `mac`, no tags, no releases, no history rewriting. The owner will say when to push.
2. **Where you may write:** `rust\` and `docs\rust\`. Everything else in this repository is read-only, including `src\`, `tests\`, `tools\`, `installer\` and this plan. Temporary files go in `rust\target\` or the system temp folder.
3. **`D:\Rie\Claude\Folder Organizer` is read-only.** You copy code out of it (section 4.4). Never change, build or commit there.
4. **The owner uses TaskIsland every day.** Never read, copy or change `%LOCALAPPDATA%\TaskIsland`, the installed program in `%LOCALAPPDATA%\Programs\TaskIsland`, or the Run value named `TaskIsland`. Never stop a process named `TaskIsland`. Stop only a process you started, by its Id.
5. **Every run of either app uses `TASKISLAND_ROOT`** set to a temporary folder. The Rust build also has its own names (section 5.2).
6. **The island stays see-through and the look does not change.** No solid window, no restyle.
7. **Only the crates in section 4.2.** Need another one? Write the reason in `PROGRESS.md` under "Blocked" and go on with something else.
8. **Security-software rules** in `docs/PLAN.md` section 7.11 apply to Rust too: no keyboard or mouse hooks, no reading other processes, no shells started by the app, no network except the update check, no packers.
9. **Do not run installers**, restart Explorer, change Windows settings, or put the PC to sleep. Write these as `needs-owner-check`.
10. **Honest status.** A step is `done` only when its *Accept* check really ran and passed. If a person must look or do something, use `needs-owner-check`. If a ported test fails, fix the code, never the expected value.
11. **Stuck after three attempts?** Write what you tried under "Blocked", mark the step `blocked`, and continue with a step that does not depend on it.
12. **Stop at Gate A and Gate B** and wait for the owner.

---

## 3. The loop for every step

1. `git branch --show-current` must say `rust-rebuild`. `git status` must be clean.
2. Read the C# files and tests the step names. Also read the comments: many explain a bug that was fixed.
3. Write the Rust code, then port the named tests: same name in snake_case, same inputs, same expected values. A `[Theory]` becomes one test with a table of its `InlineData` rows.
4. From `rust\`, all three must pass without warnings:
   ```powershell
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
5. Do the step's *Accept* check. For anything visible: make the picture, **open the picture and look at it**, next to the C# one.
6. Update `rust/PROGRESS.md`: status, test count, deviations.
7. Commit: `rust: Rx.y short description`.

Code rules:
- `unsafe` only in `ti-win` and `ti-ui`, each block with a `// SAFETY:` comment.
- No `unwrap()`/`expect()` outside tests, unless a comment says why it cannot fail. In release a panic ends the app.
- Never guess a Windows function signature. Look in `%USERPROFILE%\.cargo\registry\src\*\windows-*` or on docs.rs.
- User-visible texts appear once in the code, in the module that owns them, copied exactly from the C# (including `…`, `·`, `—`, `⏰`).

**Sessions.** Start a fresh session for each phase (Phases 1, 6, 7 and 9 may need two or three). `PROGRESS.md` is the handover: at the end of a session write under "Handover" what the next one must know, in at most ten lines.

---

## 4. Architecture (decided, do not revisit)

### 4.1 Stack

| Concern | Decision |
|---|---|
| Windows API | `windows` crate 0.101 |
| Drawing | Direct2D + DirectWrite into a 32-bit premultiplied bitmap (`ID2D1DCRenderTarget`), shown with `UpdateLayeredWindow(ULW_ALPHA)`. Clear pixels let clicks through by themselves. |
| Settings window and dialogs | Normal Windows windows with a title bar. Same drawing code, copied to the window in `WM_PAINT`. |
| Widgets | Own small widget tree, copied from GlassFolders (`gf-ui`) and extended |
| Shadow | Blurred on the CPU once per size, kept in memory |
| Animation | Values computed from the real clock. A window timer (10 ms) runs **only** while something moves. |
| Threads | One UI thread. Worker threads only for: pipe server, update check, backup/export/import file work. Results come back with `PostMessageW`. |
| Database | `rusqlite`, `bundled` + `backup`. Called directly on the UI thread (each call takes well under a frame). |
| Dates | `chrono`: `DateTime<Utc>` for stored moments, `NaiveDateTime` for local due dates. |
| Screen readers and UI tests | `accesskit` + `accesskit_windows` |
| Update check | WinHTTP (from GlassFolders `http.rs`), no TLS crate |
| Saving PNG pictures | WIC (from GlassFolders `wic.rs`) |

### 4.2 Allowed crates

`windows` and `windows-core` 0.101, `rusqlite` 0.44 (`bundled`, `backup`), `chrono` 0.4, `serde` + `serde_json` 1, `fancy-regex` (the C# date patterns use look-ahead and look-behind, which `regex` cannot do), `unicode-normalization` (search ignores accents), `accesskit` 0.25, `accesskit_windows` 0.35. Build: `embed-resource` 3. Tests: `tempfile` 3.

`accesskit_windows` uses its own older copy of the `windows` crate. That is fine; convert handles as in 4.6.

### 4.3 Layout

```
rust/
  Cargo.toml        workspace
  PROGRESS.md       log and handover (exists; keep its headings)
  README.md         how to build, run and test
  .gitignore        target/  shots/  *.log
  crates/
    ti-core/        rules without Windows or files. Port of TaskIsland.Core.
    ti-data/        SQLite, backups. Port of TaskIsland.Data.
    ti-win/         Windows calls. Port of TaskIsland.Windows + tray, clipboard, dialogs, http.
    ti-ui/          drawing, windows, widgets, animation, theme, accessibility
    ti-app/         the program: model, island, panel, settings, services
  tools/            compare.ps1, interop.ps1, ui-tests/ (adapted copies)
  installer/        TaskIsland-Rust.iss (Phase 10)
```

`ti-app → ti-ui → ti-win → ti-core`, `ti-app → ti-data → ti-core`. `ti-core` and `ti-data` never use the `windows` crate.

```toml
[workspace.package]
version = "2.0.0"
edition = "2024"
publish = false

[profile.dev]
opt-level = 1
[profile.dev.package."*"]
opt-level = 2

[profile.release]
opt-level = 3
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true
```

The program file is **`TaskIslandRust.exe`** during the rebuild, so it can never be confused with the installed `TaskIsland.exe`.

Features of `ti-app`:
- `final-identity` (off): the real names and data folder. Only the owner and Opus turn it on, after Gate B.
- `dev-tools` (off): keeps the test options of section 5.4 in a Release build, for measuring. Code guard: `#[cfg(any(debug_assertions, feature = "dev-tools"))]`. The two features together must not compile (`compile_error!`).

### 4.4 Code to copy from GlassFolders

From `D:\Rie\Claude\Folder Organizer\rust\crates`, tag `v2.0.1` (use `git show v2.0.1:rust/crates/...` or copy the files when `git status` there is clean). It is the owner's own code; no licence text needed. Rename `gf_` to `ti_`, remove what TaskIsland does not use (glass, wallpaper, desktop icons, shortcuts), copy the tests that still apply.

| GlassFolders file | Use for |
|---|---|
| `gf-ui/src/window.rs` | see-through window host (needs changes, R3.3) |
| `gf-ui/src/graphics.rs`, `text.rs`, `geometry.rs`, `anim.rs` | canvas, text, WPF path strings, animation |
| `gf-ui/src/widget/*` | widget tree, `Border`, `Grid`, `Stack`, `ScrollView` |
| `gf-ui/src/controls/{basic,slider,textbox}.rs` | buttons, toggles, slider, one-line text box with IME |
| `gf-ui/src/menu.rs`, `tooltip.rs` | context menus, tooltips |
| `gf-ui/src/dialogs/message_box.rs` | shape of a modal dialog |
| `gf-win/src/{single_instance,message_window,tray,startup,monitors,http,clipboard,clock,com,ime,native_menu,wic}.rs`, `shell/dialogs.rs` | the matching Windows parts |

GlassFolders does **not** have these, so they are new here: screen-reader support, several-line text box, undo in text boxes, a list that only builds visible rows, a drop-down (combo) box, SQLite.

### 4.5 How the program is put together

- **`model::Island`** is the port of `IslandViewModel`: plain Rust, no Windows types, tested with a temporary database and a fake clock. The outside world calls methods such as `add()`, `tick(id, true)`, `timer(TimerId)`. Each method changes the state and returns `Vec<Effect>`.
- **`Effect`** examples: `Arm(TimerId, Duration)`, `Cancel(TimerId)`, `React(Reaction)`, `ShakeQuickAdd`, `DataChanged`, `RowsLeaving(ids, kind)`, `Redraw`. The app loop carries them out.
- **Database first.** Like C#: change the database, then reload, then update the screen. On error: log, red notice, Sad face, reload.
- **Leaving rows.** In C# the reload waits for the leave animation. In Rust the model is updated at once and the view keeps drawing the leaving rows as "ghosts" until their animation ends.
- **Never call out while borrowed.** Window messages can arrive inside other calls (`SetWindowPos`, menus, dialogs). Collect effects, end the borrow, then run them.

### 4.6 Screen-reader support that is known to work

```rust
// Create the window (hidden), then the adapter, then show the window. This order matters.
let adapter = accesskit_windows::Adapter::new(accesskit_windows::HWND(hwnd.0), false, action_handler);

// In the window procedure, for WM_GETOBJECT:
let result = adapter.handle_wm_getobject(
    accesskit_windows::WPARAM(wparam.0), accesskit_windows::LPARAM(lparam.0), &mut activation_handler);
if let Some(r) = result { let r: accesskit_windows::LRESULT = r.into(); return LRESULT(r.0); }
```

- The action handler may run on another thread: post a message to the UI thread, never touch widgets there.
- End the borrow of window state before `r.into()`: it can send another `WM_GETOBJECT`.
- Update the tree only through `update_if_active`, so it costs nothing when no screen reader is on.
- Roles: button → `Button`, tick circle and switches → `CheckBox` with toggled state, segments and navigation → `RadioButton`, text boxes → `TextInput` with value and `SetValue`, sliders → `Slider`, drop-downs → `ComboBox`, plain text → `Label`.

---

## 5. Compatibility contract

### 5.1 Data

| What | Where |
|---|---|
| Database | `<root>\Data\taskisland.db` |
| Backups | `<root>\Backups\` |
| Logs | `<root>\Logs\taskisland-yyyyMMdd.log`, kept 14 days, line format in `FileLogger.cs` |

- `<root>` is `%LOCALAPPDATA%\TaskIsland`, or `TASKISLAND_ROOT` when set.
- Schema version stays **5**. Copy the five migrations word for word from `Migrations.cs`. **Add no migration**, so the owner can always go back to C# 1.2.1.
- Same per-connection settings as `Database.cs` (`foreign_keys`, `busy_timeout`, `cache_size`, WAL, 5 s limit).
- Same error sentences, for example "The database was created by a newer version of TaskIsland (schema X, this version supports Y)."
- Stored formats: moments as .NET "o" text with **7** decimals and `Z` (`2026-12-22T03:15:00.1234567Z`; cut chrono's nanoseconds to 100 ns), local dates as in `IsoDate.cs`, repeat rules and other enums by name, true/false as `true`/`false`, numbers with a dot.
- All setting keys, defaults and limits as in `AppSettings.cs`. Unknown keys in the table stay untouched.
- Backup file names, the kinds and how many are kept: `BackupService.cs`.
- JSON export format 2, and reading of format 1 and 2: `JsonTransfer.cs`. Same content is enough; the bytes may differ (C# writes `\u` codes for non-English letters).

### 5.2 Names

| Name | C# and the final Rust build | Rust during the rebuild |
|---|---|---|
| Program file | `TaskIsland.exe` | `TaskIslandRust.exe` |
| Data root without `TASKISLAND_ROOT` | `%LOCALAPPDATA%\TaskIsland` | `%LOCALAPPDATA%\TaskIsland-RustDev` |
| Base name for lock and pipe | `TaskIsland-7F3A9C2E` | `TaskIsland-RustDev-7F3A9C2E` |
| Run key value | `TaskIsland` | `TaskIsland-RustDev` |
| Run key path under `TASKISLAND_ROOT` | `Software\TaskIsland-Test\Run` | same, with the Rust value name |
| Tray text | `TaskIsland — …` | `TaskIsland (Rust) — …` |
| Installer AppId | `39F89B18-992E-4E46-8881-1E8CCC6F1D16` | a new GUID, name "TaskIsland (Rust preview)" |

All of these live in one module, `ti_core::identity`. Lock, pipe and test scope rules: `SingleInstance.cs` and `App.xaml.cs` (`Scope`). Other fixed numbers (hotkey id `0x7A01`, display-state GUID) stay the same.

While the owner's TaskIsland runs, `Ctrl+Alt+T` is taken, so the Rust build logs "could not be registered (1409)". That is expected.

### 5.3 Window class names (used by the test scripts)

`TaskIsland.Island`, `TaskIsland.Popup` (menus, calendar, tooltips), `TaskIsland.Settings`, `TaskIsland.Dialog`, `TaskIsland.Tray`, `TaskIsland.Notices`.

### 5.4 Command line and test switches

Always: `--startup`. Only with `dev-tools` or a Debug build: every option in `App.xaml.cs` (`LaunchOptions.Parse`) with the same spelling and effect: `--demo`, `--snap`, `--snap-delay`, `--theme`, `--no-mascot`, `--filter`, `--companion`, `--settings`, `--snap-settings`, `--pop-seconds`, `--focus-seconds`, `--reduced-motion`, `--full-motion`. Environment: `TASKISLAND_ROOT`, `TASKISLAND_RUNKEY` (always), `TASKISLAND_UPDATE_URL` (only `http://127.0.0.1:`), `TASKISLAND_UPDATE_DELAY_SECONDS` (test builds only).

`--snap` must give the same picture as C#: the window content on a blue gradient (`#466EC8` to `#1E378C`, 60°), at the monitor's scale (`SnapAndExit` in `IslandWindow.xaml.cs`).

### 5.5 Allowed differences

Only these: Settings > About "Runtime" says `Rust <version>`; third-party notices; exact letter smoothing; window class names; the names in 5.2. Anything else goes under "Deviations" in `PROGRESS.md` with a reason.

---

## 6. Where each C# file goes

| C# (lines) | Rust | Phase |
|---|---|---|
| **Core/Models**: AppSettings 302, TaskItem 54, TodoList 22, TransferData 32, TaskFilter, TaskStep, Priority, FocusEntry, RepeatRule (33) | `ti-core::model` | 1 |
| **Core/Mascot**: CompanionRules 86, ReactionRules 108, TickStreak 26 | `ti-core::mascot` | 1 |
| **Core/Services** dates: DueInput 49, DueLabel 36, DueRefresh 24, IsoDate 37, QuickAddParser 259, RepeatRules 95, SnoozeRules 34 | `ti-core::dates` | 1 |
| **Core/Services** tasks: ReorderRules 44, TaskScope 62, TaskSearch 108, TaskSorter 52, TaskStats 25, WeekStats 97 | `ti-core::tasks` | 1 |
| **Core/Services** reminders and focus: ReminderMarks 35, ReminderScheduler 80, ReminderText 86, FocusSession 119 | `ti-core::reminders`, `focus` | 1 |
| **Core/Services** other: HotkeyGesture 95, ImportService 73, JsonTransfer 296, ScreenRules 255, StartupPolicy 32, UpdateCheck 90 | `ti-core::{hotkey,transfer,screen,startup,update}` | 1 |
| **Core/Services** Interfaces 117, IClock 14 | plain structs in `ti-data`; a `Clock` trait in `ti-core` | 1, 2 |
| **Data**: Database 100, Migrations 85, Sql 90, AppPaths 31 | `ti-data::{db,migrations,paths}` | 2 |
| **Data**: SqliteTaskRepository 472, SqliteTodoListRepository 150, SqliteSettingsStore 48, SqliteActivityLog 61 | `ti-data::{tasks,lists,settings,activity}` | 2 |
| **Data**: BackupService 250, DataMaintenanceService 52 | `ti-data::{backup,maintenance}` | 2 |
| **Windows**: WindowStyler 33, MonitorService 50, Dwm 51 | `ti-win::{styler,monitors,dwm}` | 3 |
| **Windows**: PowerEventsService 65, FullScreenDetector 105, HotkeyService 49, Hotkeys 18, ProcessPower 28, SingleInstance 126, StartupRegistration 34 | `ti-win`, same names | 8 |
| **Windows/Native** (231) | not ported: use the `windows` crate | – |
| **App/Controls**: Anim 49, FluentEase 57, ProgressRing 55 | `ti-ui::{anim,ring}` | 3 |
| **App/Controls**: IslandHost 567, FaceRig 418; **App/Mascot** 163 | `ti-app::island::{host,face,expressions}` | 3 |
| **App/Themes**: Dark 29, Light 29, Controls 483, FormControls 171 | `ti-ui::theme` and `controls` | 3, 4 |
| **App/Controls**: MiniCalendar 118, PriorityChip 18, SearchHighlight 47, DragLift 238 | `ti-app::panel` | 4, 6 |
| **App/ViewModels**: IslandViewModel 1006, its Focus 61, Lists 319, Reminders 127, Search 104, Update 66, Week 89, plus ListChip 89, TaskItem 356, StepDraft/StepRow 37, WeekCard 105 | `ti-app::model` | 5 |
| **App/Views**: PanelView 713 + 331, Drag 429, ListSwitcher 128, TaskRow 379 + 368 | `ti-app::panel` | 6 |
| **App/Views**: IslandWindow 92 + 1457 | `ti-app::island::window` (rest state in 3, all in 7) | 3, 7 |
| **App/Services**: MotionPolicy 86, IslandPositioner 110 | `ti-app::{motion,positioner}` | 3 |
| **App/Services**: ReactionDirector 287, FocusService 233, ReminderService 208, EfficiencyMode 60 | `ti-app::services` | 7 |
| **App/Services**: RecoveryCoordinator 329, TrayIconService 180, TrayIconArt 104, StartupManager 68, StartupFailureDialog 47; **App.xaml.cs** 574; **FileLogger** 56 | `ti-app::{services,main,log}` | 8 (log in 3) |
| **App**: SettingsWindow 429 + 105, SettingsViewModel 278, Data 390, Lists 166, Update 95, SettingsControls 206 + 326, SettingsApplier 203, SettingsLauncher 63, Appearance 66, DialogWindow 212, UpdateService 218 | `ti-app::settings` | 9 |

---

## 7. Phase 0: setup

**R0.1 Workspace.** Create the layout of 4.3 with empty crates, `rust/README.md`, `rust/.gitignore`, `ti_core::identity` with a test for both sets of names. Embed the icon (`src/TaskIsland.App/Assets/TaskIsland.ico`), version information and a manifest in `TaskIslandRust.exe`. The manifest is the C# `app.manifest` **plus** the Common Controls 6 dependency (needed by the start-up error dialog; without it a program that uses `TaskDialogIndirect` does not start at all).
*Accept:* the three cargo commands pass; the exe's properties show icon, version 2.0.0 and company RieSources.

**R0.2 Reference pictures.** Write `rust/tools/compare.ps1`:
1. Build the C# Debug app once (`dotnet build TaskIsland.sln -c Debug --nologo`).
2. Make a temporary root, start the C# app once with `--startup` to create the database, stop it by Id, fill it with `tools/ui-tests/seed.py`.
3. For each picture in a list: copy the root twice, run C# and Rust with the same options and `--snap`, save `C#`, `Rust` and side by side in `rust/shots/`.
4. Print size in pixels of both and the average colour difference.

One picture takes about 3.5 s; run C# pictures up to 3 at a time, each with its own root. Make both pictures on the same day and in the same run, because labels depend on today's date. Picture list: `mini`, `info`, `peek`, `sleepy`, the 12 `face:` names, `panel`, `edit`, `newlist`, `deletelist`, `calendar`, each Dark and Light where it matters, `info` and `panel` with `--no-mascot`, and the six `--settings` pages.
*Accept:* all C# pictures exist; you opened three of them and they show made-up tasks, not the owner's.

**R0.3 Copy the GlassFolders code** (4.4) into `ti-ui` and `ti-win`, renamed and trimmed.
*Accept:* builds without warnings; the copied tests pass; no `gf_` left in the code.

---

## 8. Phase 1: rules (`ti-core`)

Straight port, file by file. Read **section 12.1** first; it lists where C# and Rust quietly differ. Tests are in `tests/TaskIsland.Core.Tests`.

- **R1.1** Helpers in `ti_core::text` (`utf16_len`, `take_utf16`, `eq_ignore_case`), `IsoDate`, models, `AppSettings` with all keys, defaults and limits. Tests: `AppSettingsTests`.
- **R1.2** `DueLabel`, `DueInput`, `DueRefresh`, `RepeatRules`, `SnoozeRules`. Tests: `DueLabelTests`, `DueRefreshTests`, `RepeatRulesTests`, `SnoozeTests`.
- **R1.3** `QuickAddParser` with `fancy-regex`, patterns copied exactly. Tests: `QuickAddParserTests`.
- **R1.4** `TaskSorter`, `TaskStats`, `TaskScope`, `ReorderRules`, `WeekStats`. Tests with those names.
- **R1.5** `TaskSearch`: fold each letter (split accents off, drop them, ignore case) and keep the original position for highlighting. Tests: `TaskSearchTests`.
- **R1.6** `ReminderScheduler`, `ReminderMarks`, `ReminderText`, `FocusSession`. Tests: `ReminderSchedulerTests`, `ReminderMarksTests`, `ReminderAlertTests`, `FocusSessionTests`.
- **R1.7** `JsonTransfer`, `ImportService`. Tests: `JsonTransferTests`. Read the file with `serde_json::Value` and check by hand like the C#, so the error sentences stay the same.
- **R1.8** `ScreenRules`, `HotkeyGesture`, `StartupPolicy`, `UpdateCheck`. Tests: `DragPlaceTests`, `Phase4RulesTests`, `UpdateCheckTests`.
- **R1.9** `ReactionRules`, `CompanionRules`, `TickStreak`, and what is left. Tests: `ReactionRulesTests`, `CompanionRulesTests`, `Phase3RulesTests`, `Phase5RulesTests`.

*Phase 1 accept:* every test method in `tests/TaskIsland.Core.Tests` has a Rust test. Write a small script or a table in `PROGRESS.md` that lists C# method → Rust test and shows none missing. (`dotnet test` counts 719 cases because each `InlineData` row counts; compare methods and rows, not only totals.)

---

## 9. Phase 2: database (`ti-data`)

Tests are in `tests/TaskIsland.Data.Tests`; each uses a real temporary database file.

- **R2.1** Paths, connection, migrations, safety copy before an upgrade. Tests: `MigrationTests`, `UpgradeSafetyTests` (use the existing fixture `taskisland-1.1.0.db`, copied to a temp folder).
- **R2.2** Settings store and activity log. Tests: `SettingsStoreTests`, `ActivityLogTests`.
- **R2.3** Lists. Tests: `ListRepositoryTests`.
- **R2.4** Tasks: add, edit, tick, repeat, snooze, steps, reorder, delete and undo. Everything the C# does in one transaction stays in one transaction. Tests: `TaskRepositoryTests`, `RepeatSnoozeStorageTests`, `StepsStorageTests`.
- **R2.5** Backup, restore, clean-up, reset, import. Tests: `BackupServiceTests`, `DataMaintenanceServiceTests`, `ImportServiceTests`. Close every connection before files are moved.
- **R2.6** Interchange check, `rust/tools/interop.ps1`: a database written by the C# app opens in Rust and the other way round. Dump all tables with a small Python script (`python -I`, `sqlite3`) and compare schema text, `user_version`, rows and date text.

*Phase 2 accept:* all Data tests ported (same table as Phase 1); `interop.ps1` shows no difference in either direction.

---

## 10. Phase 3: the resting island, then Gate A

Numbers for this phase are in section 13. Read `IslandHost.cs`, `FaceRig.cs`, `Expressions.cs` completely before starting.

- **R3.1 Theme.** All colours from `Dark.xaml`, `Light.xaml` and the fixed brushes in `Controls.xaml`; fonts with fallbacks; follow the Windows light/dark setting and accent colour (`Appearance.cs`). *Accept:* a test reads the XAML files as text and compares every colour.
- **R3.2 Animation.** `FluentEase`, `Anim.To`, `Anim.Keys`, `MotionPolicy`. *Accept:* tests for the curve at 0, 0.1 … 1 against values worked out from `FluentEase.cs`; an animation that gets one late frame still ends on time.
- **R3.3 Window host.** Change the copied `window.rs`: `UpdateLayeredWindow` must set **position, size and picture in one call** (GlassFolders sets only size), otherwise the island jumps when it opens upwards. Add title-bar windows (`WM_PAINT`) for Phase 9 as a second kind of host. Draw the first picture **before** showing a window.
- **R3.4 Island shape.** Port `IslandHost`: all states, screen edges, colours, gloss, outline, glow, shadow, reminder pulse, alert border.
- **R3.5 Face.** Port `FaceRig` and all 12 expressions.
- **R3.6 Position and window styles.** `IslandPositioner`, `WindowStyler`, `MonitorService`, `Dwm`. Topmost, not in Alt+Tab or taskbar, never takes focus while closed.
- **R3.7 Start and log.** `main.rs` with the options needed so far, log file, `--snap`, `--demo mini|info|face:…|cycle:N` (an empty panel shell is enough). An error at start must be logged and shown.
- **R3.8 Accessibility base** (4.6): the island has its C# name ("TaskIsland: 3 tasks").

*Phase 3 accept:*
1. `compare.ps1` for `mini`, `info`, all faces, `sleepy`: same pixel size, same positions within 1 pixel, colours within 3 of 255 away from edges. You looked at every pair.
2. A click 20 pixels beside the pill reaches the window underneath (`WindowFromPoint`, see `UI6` in `docs/TESTING.md`).
3. `--demo cycle:50` in a Release build with `dev-tools`: at least 55 frames a second during movement (log the count), memory growth under 3 MB.

### Gate A: STOP

Write `docs/rust/GATE-A.md`: measurements next to section 1, a few side-by-side pictures (made-up tasks only, in `docs/rust/samples/`), what differs, what is risky. Commit, set Gate A to `waiting-for-owner`, stop.

---

## 11. Phases 4 to 10

### Phase 4: controls
Looks and states come from `Controls.xaml`, `FormControls.xaml` and their triggers.
- **R4.1** Buttons and chips: icon, small icon, pill, primary round, text, primary, danger, link, choice chip, swatch, segment, list chip, round check, priority chip. Hover, pressed, focus ring, disabled.
- **R4.2** Keyboard focus: Tab and Shift+Tab order, Enter and Space, focus ring only for keyboard use (as WPF does).
- **R4.3** Text box: placeholder, selection by mouse and keyboard, double-click selects a word, Ctrl+A/C/X/V/Z/Y, maximum length, IME (Chinese typing), right-click menu, value through UI Automation.
- **R4.4** Several-line text box for notes (wraps, 52 to 96 high, then scrolls, Enter makes a new line).
- **R4.5** Overlay scroll bar (4 px, 8 px on hover), wheel and touchpad scrolling by pixels.
- **R4.6** Virtual list: rows with different heights, builds and draws only visible rows, keeps its place when rows change.
- **R4.7** Pop-ups in their own windows: context menu, drop-down, tooltip, date calendar. Closing rules as in WPF: click outside, Esc, loss of focus.
- **R4.8** `--demo gallery` shows all controls, Dark and Light.

*Accept:* gallery pictures looked at next to the C# panel and settings pictures; tests for text editing (including emoji and Chinese), list places and focus order. IME typing is `needs-owner-check`.

### Phase 5: model
- **R5.1** `Island`: load, reload, counts, filter, list choice, notices, undo, one operation at a time, error path.
- **R5.2** Quick add with typed dates; tick, untick, the 2-second stay; delete and undo; edit with steps; reorder; Today with headings.
- **R5.3** The parts Lists, Search, Week, Reminders, Focus, Update.

C# has no unit tests for its view model (only UI scripts), so **write new tests**: at least one per public method, plus: failed database call shows the notice and restores the state; two deletes and two undos; ticking the last task; ticking a repeating task; midnight in Today; a list deleted while selected; a restore while a card is open.
*Accept:* those tests pass; every public member of the `IslandViewModel*.cs` files is ported or listed with a reason.

### Phase 6: panel
- **R6.1** Panel frame, header with face, list chips, the drop-down switcher and list menu (`PanelView.ListSwitcher.cs`).
- **R6.2** Quick add, typed-date line, priority and list choice, shake on empty.
- **R6.3** Task rows: all parts of `TaskRow.xaml`, hover buttons, tick animation, enter and leave animations, steps, search highlight.
- **R6.4** Edit form with calendar, time, repeat, list, steps and all keys.
- **R6.5** Bars (undo, notice, reminder), progress line, footer filter, empty state, search box.
- **R6.6** Cards: new/rename list, delete list, confirm, This week.
- **R6.7** Drag and drop of rows and chips. Use the mouse directly (`SetCapture`) instead of Windows drag and drop: same 6-pixel start, floating copy, gap, auto-scroll, "not allowed" pointer, Esc cancels.
- **R6.8** All shortcuts: `HandlePanelKey` in `IslandWindow.xaml.cs` and the row keys in `TaskRow.xaml.cs`. Every name in `AutomationProperties.Name` of `PanelView.xaml` and `TaskRow.xaml`.

*Accept:* pictures `panel`, `edit`, `calendar`, `newlist`, `deletelist` next to C#, Dark and Light; positions within 2 pixels. Adapted scripts pass: `steps`, `repeat`, `today_search`, `listswitcher`, `week`, `chipdrag`, `rowdrag`.

### Phase 7: living island
- **R7.1** `ReactionDirector` with all timers and pauses; companion movements; greeting; sleepy.
- **R7.2** Mouse: hover → Curious → Info → peek, click, auto-collapse, tuck to a 6-pixel line, click outside.
- **R7.3** Open and close with the window growing before and shrinking after; the panel opens up near the bottom edge; height limits; focus goes to the panel on open and back on close.
- **R7.4** Reminder pill: sizes, one or two rows of buttons, queue, 5 or 10 seconds, held while hovering, border, hand-over to the panel bar.
- **R7.5** `ReminderService` and `FocusService` with their one-shot timers; focus pill and its buttons; finished focus.
- **R7.6** Drag to place: snapping, edges, saved place, hop with arrow keys, excited face.
- **R7.7** `EfficiencyMode`; at rest no timer runs except the planned one-shots.

*Accept:* pictures `info`, `peek`, both with and without mascot; adapted scripts pass: `focus`, `snooze`, `dragplace`, `p5a`, `p5c`, `p5f`.

### Phase 8: Windows
- **R8.1** Start order and exit exactly as `App.xaml.cs`; single instance and pipe (only the same user may connect); a second start opens the first.
- **R8.2** Tray icon drawn as in `TrayIconArt`, menu, click and double-click, notification with click action, text.
- **R8.3** Hotkey, start with Windows, start-up error dialog with its three choices.
- **R8.4** `RecoveryCoordinator`: sleep, lock, display change, scale change, clock change, Explorer restart, full-screen apps.
- **R8.5** Daily backup and clean-up timers, crash log.

*Accept:* adapted scripts pass: `p4a`, `p4b`, `p4c`, `p4f`. Needs the owner: `p4d` (covers the screen), `p4e` (restarts Explorer), real sleep, second monitor.

### Phase 9: settings
- **R9.1** Window (640 × 580, smallest 560 × 460, dark title bar), navigation, cards, rows, switch, segments, slider, drop-down, shortcut box. Only one window; dropped from memory when closed.
- **R9.2** General, Appearance, Behaviour with every row and its live effect (`SettingsApplier.cs`).
- **R9.3** Lists page and the dialogs of `DialogWindow.cs`.
- **R9.4** Data page: export, import (merge or replace), backup, restore, delete backups, clear completed, reset. File work on a worker thread; the window stays usable and shows that it is busy.
- **R9.5** About page and `UpdateService`: same address, limits (10 s, 1 MB, no redirects) and the question on the second day.

*Accept:* the six settings pictures Dark and Light; adapted scripts pass: `p5b`, `backupui`, `update`, `p6a`, `p6b`; memory after closing Settings returns to within 3 MB.

### Phase 10: finish, then Gate B
- **R10.1** Run all adapted scripts once more, one at a time, and all pictures.
- **R10.2** Third-party notices from `cargo tree` with licences, in `rust/THIRD-PARTY-NOTICES.txt`.
- **R10.3** `rust/installer/TaskIsland-Rust.iss`: a copy of `installer/TaskIsland.iss` with the preview names of 5.2, its own folder and Run value. Build it with Inno Setup into `rust\target\installer\`. **Do not run it.**
- **R10.4** Measure everything in section 1, C# and Rust side by side, same options and data (`perf.ps1`, `idlecpu.ps1` adapted; the C# side is a Release build made with `dotnet build`). Five minutes for idle CPU, both at the same time.
- **R10.5** Go through section 14 and give every line a status.

### Gate B: STOP

Write `docs/rust/GATE-B.md`: measurements, parity list, deviations, blocked steps, known bugs, and every `needs-owner-check` with how to do it and what to expect. Commit, stop. The Opus review happens here.

---

## 12. Traps

### 12.1 C# and Rust differ here

| C# | In Rust |
|---|---|
| `string.Length`, `[..500]` count UTF-16 units | use `utf16_len` / `take_utf16`; never cut an emoji in half |
| `Math.Round(x)` rounds .5 to the even number | `round_ties_even()` |
| `Math.Round(x, AwayFromZero)` (`TaskStats`) | `round()` |
| `OrdinalIgnoreCase` ignores case in all alphabets | `eq_ignore_case` helper, not `eq_ignore_ascii_case` |
| SQLite `COLLATE NOCASE` ignores case only for A–Z | leave it to SQLite |
| regex positions are UTF-16 | byte positions; convert before showing highlights |
| dates in `DueLabel` are always English | own month and day tables, not Windows language |
| `MiniCalendar` uses the user's language and first weekday | `GetLocaleInfoEx`, `GetDateFormatEx` |
| `DateTime` subtraction can be negative | check before turning it into a `Duration` |
| exceptions carry the sentence for the user | error type with `User(String)` and `Internal(..)`; same sentences |
| local time that does not exist or exists twice (clock change) | handle all three results of `chrono`'s `from_local_datetime`; never `unwrap` |

### 12.2 Mistakes that happened in the GlassFolders rebuild

1. **Dead tray icon.** The message loop only passed on some message numbers. Every message goes to its window; handle sent messages as well as posted ones.
2. **Lost messages while a menu or dialog was open.** Those run their own loop. Timers, reminders and tray must keep working then.
3. **A late "close" from an old pop-up closed the new one.** Give each pop-up a number and check it.
4. **One bad value replaced all data with defaults.** A bad setting means the default for that one setting, nothing else. Never overwrite data that could not be read.
5. **Windows not made again** after an Explorer restart or a failure at start.
6. **Scale change ignored** (`WM_DPICHANGED`): text, saved text layouts, shadow and position must all follow.
7. **Reset went on although the safety backup failed.** It must stop.
8. **Silent start failure.** Always a log line and a message.
9. **Animation too slow** because it counted frames. Use the clock.
10. **Flash at full size** when a window opened before its first picture was drawn.
11. **Frozen window** during network or file work on the UI thread.
12. **Test pictures differed from the app** because they used other code. `--snap` uses the real drawing code.
13. **Missing tooltips.** Every `ToolTip` in the XAML counts.

### 12.3 Special to TaskIsland

- Windows broadcasts (`WM_DISPLAYCHANGE`, `WM_TIMECHANGE`, `WM_SETTINGCHANGE`, `TaskbarCreated`) do **not** reach message-only windows. Use a hidden normal window for tray and notices.
- Lock and unlock need `WTSRegisterSessionNotification`.
- `⏰` and `✓` are drawn in one colour in C#. Do not switch on colour emoji in DirectWrite.
- Use greyscale letter smoothing, never ClearType, on see-through windows.
- Numbers in the pill and footer have equal width (OpenType feature `tnum`).
- The WPF shadow (`BlurRadius` 28) is close to a Gaussian blur; tune the CPU blur against the picture, not by number.
- The window has clear space around the panel. Only the drawn shape reacts to the mouse; the soft shadow must not catch clicks (check how C# behaves there and match it).
- Alt+F4 only closes the panel. Only Exit ends the app.
- A closed island never takes focus from the program the owner types in.
- `WM_MOUSELEAVE` (0x02A3) is missing in the `windows` crate; GlassFolders defines it itself.

---

## 13. Main numbers (the C# has them all)

**Durations.** Fast 120 ms, Normal 200, open 260, close 180. Reduced motion: Fast and Normal 0, open and close 120. Animations off: all 0. Curves: slow-down `cubic-bezier(0.2, 0, 0, 1)`, speed-up `(1, 0, 0.8, 1)`, applied per key frame.

**Sizes (DIP).** Window 452 × 64 closed, 452 × 600 open. Panel 420 wide, at most 550 high. Small states are drawn at 0.8: Mini 120 × 32, Reaction 232 × 56, Info 200 (setting 160 to 280) × 36, focus 220 × 36 (160 without mascot). Panel corners 24. Small states: height × 0.3 when flush with the top or bottom edge, otherwise half the height.

**Opening.** Old content gone at 30 %, new content from 35 %. Colour changes in the half nearest the small state. Panel content slides 6.

**Shadow.** Blur 28, down 8, strength 0.35 dark and 0.14 light; hidden while the shape moves.

**Reminder.** Pulse: ring grows 1 → 1.12 and fades, 600 ms, twice. Border `#FF3B30`, line 2.5, blinks every 450 ms. Shown 5 s, 10 s with buttons.

**Face.** Frame 240 × 64, eyes at (86, 32) and (154, 32), mouth (120, 42), extra (220, 14). Parts shrink to 0.6 in 80 ms, new ones grow in 120 ms.

**Rows.** At least 52 high (38 compact). Enter: 200 ms from −8. Delete: 180 ms, height to 0.6. Slide out: 220 ms, 48 to the right. Lifted row scale 1.03, chip 1.05, source 20 % visible.

**Waits.** Hover to Info 400 ms, peek 600 ms (400 without mascot), ticked row stays 2 s, undo 5 s, notice 6 s, tuck 500 ms, slider save 300 ms, recovery 750 ms then +2 s and +6 s, full-screen check 300 ms, Efficiency mode after 10 s.

---

## 14. Parity list (fill in at R10.5)

Status per line: `script`, `test`, `picture`, `needs-owner-check` or `missing`.

**Data:** opens C# data and back · upgrade from 1.1.0 with safety copy · newer database refused · backups, restore, broken file kept · export and import 1 and 2 · reset
**Tasks:** add · typed dates · priorities · lists (new, rename, colour, move, delete) · edit, notes, steps · repeat · tick, stay, next one · delete, undo twice · reorder by mouse and keys · Today · search with highlight · clear completed
**Island:** all 12 faces · companion · sleepy · hover, peek, click · focus pill · reminder pill with buttons and queue · blinking border · tuck · auto-collapse · drag to place on all edges · opens upwards · click-through
**Windows:** tray · hotkey · start with Windows · single instance · sleep, lock, display and scale change · Explorer restart · full-screen apps · Alt+F4 · second monitor · Efficiency mode
**Settings:** every row on six pages, live · dialogs · shortcut box · update check and question · light, dark, follow Windows · accent colour · opacity · row size
**Quality:** keyboard only · Narrator reads names · Chinese typing · 100, 125, 150, 200 % scale · reduced motion · targets of section 1 · no warnings

---

## 15. UI test scripts

Copies go in `rust/tools/ui-tests/`; the originals stay as they are. In the copied `uia.ps1`, take the program path from a parameter or `TI_EXE` (default: `rust\target\debug\TaskIslandRust.exe`), and change the filter `Popup*` to `*Popup*`. Scripts that look for `HwndWrapper*` or `WindowsForms*` windows use the names in 5.3. Change only what the different program forces you to change; what a script expects stays the same.

- One script at a time. They show windows on the owner's screen.
- `chipdrag`, `rowdrag` and `dragplace` move the real mouse. Ask the owner before each run of these and keep them for the end of a phase.
- When a script fails, first run the original with the C# app. If that fails too, the script or the PC is the cause; write it down.

---

## 16. After Gate B (not for the executor)

The owner and Opus review the branch and do the owner checks. If approved: turn on `final-identity`, name the file `TaskIsland.exe`, use the real installer AppId (and remove the old .NET files on upgrade), test the upgrade from 1.2.1 on a copy of real data, and release as 2.0.0. Because the database stays at version 5, going back to 1.2.1 stays possible. Until then C# is the product.

---

## 17. Texts to paste

**Start of the first session (Gemini Neon):**

> Work in `D:\Rie\Claude\TaskIsland` on the local git branch `rust-rebuild`. Read `docs/PLAN-RUST-REBUILD.md` sections 1 to 5, then `rust/PROGRESS.md`. Start with step R0.1 and follow the loop in section 3. Commit after each step and never push. Do Phase 0, then stop and tell me in plain words what works.

**Every next session:**

> Continue the TaskIsland Rust rebuild in `D:\Rie\Claude\TaskIsland`, branch `rust-rebuild`. Read `docs/PLAN-RUST-REBUILD.md` sections 1 to 5 and `rust/PROGRESS.md`, then the section of the next phase that is not finished. Do that phase step by step, commit after each step, never push. Stop at the end of the phase or at a gate, write the handover, and tell me in plain words what works and what you could not check.

**Review with Claude Opus 5.5 (at Gate A and Gate B):**

> Review the local branch `rust-rebuild` of `D:\Rie\Claude\TaskIsland` against `docs/PLAN-RUST-REBUILD.md`. Read `rust/PROGRESS.md` and the newest gate report. Check: nothing outside `rust/` and `docs/rust/` changed since the plan's commit; the contract in section 5 (run `interop.ps1`); that tests really port the C# ones (compare ten at random, look for changed expected values); each trap in section 12; the pictures side by side; the measurements, measured again. Look for bugs the tests miss. Then list what I must check myself.
