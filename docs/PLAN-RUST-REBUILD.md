# Plan: rebuild TaskIsland with Rust and C#

Status: **planned, not started.** First written 2026-12-22 against `main` at `bf51c5a` (version 1.2.1, C# / .NET 10 / WPF). Changed 2026-12-23: the owner allowed a combination, so Rust replaces only the part that is heavy (WPF: windows, drawing, animation) and the C# logic stays.

Built step by step by **Claude Sonnet 5.6 at medium effort** in Claude Code, reviewed by Claude Opus 5.6 at three points (Gate A, Midway check, Gate B).

| File | What it is for |
|---|---|
| this plan | what is built, the rules, the contract |
| [`RUST-BUILD.md`](RUST-BUILD.md) | how: every step with files, decided names, traps and checks |
| [`rust/PROGRESS.md`](../rust/PROGRESS.md) | which step is next, handover, results |
| [`docs/rust/bridge-example/`](rust/bridge-example/) | a small working program that proves the Rust and C# connection |

**Who wins when things disagree.** About behaviour and looks: the C# source. About process (branch, folders, what may be touched): this plan.

---

## 1. Goal

One TaskIsland that looks, moves and behaves the same as version 1.2.1, opens the same data, and uses much less memory.

- **Rust** makes the windows, draws, animates, and handles mouse, keyboard, tray and screen readers.
- **C#** keeps deciding: database, backups, lists, dates, reminders, focus timer, reactions, settings, update check, recovery. These are the same source files as today, compiled ahead of time into a native DLL. No .NET runtime is installed or started.

| Measure (Release build, panel closed) | C# 1.2.1 | Target |
|---|---|---|
| Private memory at rest | about 48 MB | under 20 MB |
| Private memory, panel open, 7 tasks | not measured | under 35 MB |
| Private memory growth after 200 open/close cycles | not measured for 1.2.1 | under 3 MB |
| Working set at rest | about 115 MB | under 50 MB |
| CPU at rest (5 min, same options, both apps side by side) | measure in R8.4 | not higher than C# |
| Start to visible pill | 0.78 to 0.86 s (version 1.0) | under 0.5 s |
| Installed size | 160 MB | under 15 MB |
| Installer | 53.5 MB | under 8 MB |

**Already proven** (small tests on this PC, 2026-12-22 and 2026-12-23):

| Question | Result |
|---|---|
| See-through 452 × 600 window in Rust, shape animation, 14 rows of text | 6.2 MB private at rest, 12 MB open, about 60 frames a second, 0 % CPU at rest |
| Click on the clear area next to the island | goes to the window underneath |
| Screen-reader names on such a window | button, check box and "press" work through UI Automation |
| The C# logic as a native DLL, called from Rust | all view models, services, `TaskIsland.Core`, `.Data` and `.Windows` compile **unchanged** and without warnings; DLL 6.2 MB + SQLite 1.9 MB |
| Memory of that DLL in a Rust program after real work | 8.4 MB private, 23 MB working set, everything included |
| Speed | load, open the database, first panel state: 0.1 to 0.2 s. Add a task and send the new state: 1.5 ms |
| Timers, dialogs in the middle of an action, lock and unlock, hotkey, export, errors | all 14 checks of the example pass |

Not proven yet: the final look next to the C# app, multi-line text editing, a second monitor, real sleep.

**Not part of this work**
- New features or a new look. Write ideas in `rust/PROGRESS.md` under "Ideas for later".
- Replacing the C# app. The owner and Opus decide that after Gate B (section 11).
- The Mac version (branch `mac`).

---

## 2. Hard rules

1. **Local branch only.** Work on `rust-rebuild`. Commit after every step. **Never push**, never merge, never touch `main` or `mac`, no tags, no releases, no history rewriting. The owner will say when to push.
2. **Where you may write:** `rust\` and `docs\rust\`. Everything else is read-only, including `src\`, `tests\`, `tools\`, `installer\`, `CLAUDE.md`, this plan and the build guide. Temporary files go in `rust\target\` or the system temp folder.
3. **The C# files in `src\` are linked, never copied and never changed.** If one does not compile in the brain, add a stand-in in `Compat.cs`. If that is impossible, write it under "Blocked".
4. **`D:\Rie\Claude\Folder Organizer` is read-only.** You copy code out of it (section 4.6). Never change, build or commit there.
5. **The owner uses TaskIsland every day.** Never read, copy or change `%LOCALAPPDATA%\TaskIsland`, the installed program in `%LOCALAPPDATA%\Programs\TaskIsland`, or the Run value named `TaskIsland` in the real Run key. Never stop a process by name. Stop only a process you started, by its Id.
6. **Every run of either app uses `TASKISLAND_ROOT`** set to a temporary folder.
7. **The island stays see-through and the look does not change.** No solid window, no restyle.
8. **Only the crates of section 4.3 and the NuGet packages the C# app already has.** Need another one? Write the reason under "Blocked" and go on with something else.
9. **Security-software rules** in `docs/PLAN.md` section 7.11 apply: no keyboard or mouse hooks, no reading other processes, no shells started by the app, no network except the update check, no packers.
10. **Do not run installers**, restart Explorer, change Windows settings, or put the PC to sleep. Write these as `needs-owner-check`.
11. **Honest status.** A step is `done` only when its *Done when* check really ran and passed. If a person must look or do something, use `needs-owner-check`. Never change an expected value to make a test pass.
12. **Stuck after three attempts?** Write what you tried under "Blocked", mark the step `blocked`, and continue with a step that does not depend on it.
13. **Stop at Gate A, the Midway check and Gate B** and wait for the owner.

---

## 3. The loop for every step

1. `git branch --show-current` must say `rust-rebuild`. `git status` must be clean.
2. Read the files the step names. Read the comments too: many explain a bug that was fixed.
3. Write the smallest change that does the whole step. Nothing that the step does not ask for: no extra options, no tidying of other code, no second way of doing something.
4. Run `rust\tools\check.ps1` (made in R0.1). It must end with `ALL GREEN`: formatting, clippy without warnings, Rust tests, the brain without warnings, and the bridge scenarios. Phase 0 and the end of each session also run the 962 C# tests (`-Full`).
5. Do the step's *Done when* check. For anything visible: make the picture, **open it and look at it**, next to the C# one.
6. Update `rust/PROGRESS.md`: status, results, deviations.
7. Commit: `rust: Rx.y short description`.

**Code rules**
- `unsafe` only in `ti-win`, `ti-ui` and `ti-bridge`, each block with a `// SAFETY:` comment.
- No `unwrap()`/`expect()` outside tests, unless a comment says why it cannot fail. In release a panic ends the app.
- Never guess a Windows function signature. Look in `%USERPROFILE%\.cargo\registry\src\*\windows-*` or on docs.rs.
- **A rule is written once.** If the C# already decides something (is this date valid, may this row move, where does the island go), ask the brain. Do not write it again in Rust.
- Texts that only the XAML or the code-behind has are written once in Rust, copied exactly (including `…`, `·`, `—`, `⏰`).
- Read big files in parts, only what the step needs.

**Report at the end of a session**, in plain words for a non-developer: what works now, what you tested and how, what failed, what you assumed, what you did not read or test.

---

## 4. Architecture (decided, do not revisit)

### 4.1 Who does what

| Rust | C# ("the brain") |
|---|---|
| All windows: island, pop-ups, settings, dialogs, hidden ones | View models: panel, rows, lists, search, week card, edit form, settings pages |
| Drawing, faces, themes, animation | Database, migrations, backups, export, import, reset |
| Mouse, keyboard, focus, text boxes, drag and drop | Dates, repeat, sorting, reminders, focus timer |
| When to peek, open, close, tuck, show the reminder pill (`IslandWindow.xaml.cs`) | Which face and when (`ReactionDirector`), companion moves |
| Tray icon and menu | Recovery after sleep and display changes, full-screen check, hotkey |
| Screen-reader support | Where the island goes (`IslandPositioner`, `ScreenRules`) |
| Message loop, the one timer | Update check, start with Windows, single instance, log |

### 4.2 Stack

| Concern | Decision |
|---|---|
| Windows API in Rust | `windows` crate 0.101 |
| Drawing | Direct2D + DirectWrite into a 32-bit premultiplied bitmap (`ID2D1DCRenderTarget`), shown with `UpdateLayeredWindow(ULW_ALPHA)`. Clear pixels let clicks through by themselves. |
| Settings window and dialogs | Normal Windows windows with a title bar. Same drawing code, copied to the window in `WM_PAINT`. |
| Widgets | Own small widget tree, copied from GlassFolders (`gf-ui`) and extended |
| Shadow | Blurred on the CPU once per size, kept in memory |
| Animation | Values computed from the real clock. A window timer (10 ms) runs **only** while something moves. |
| Brain | .NET 10 NativeAOT DLL, `TaskIsland.Brain.dll`, beside the program, with `e_sqlite3.dll` |
| Threads | One UI thread for Rust and the brain. C# may use worker threads inside (database, pipe, web); their results come back through `wake`. |
| Screen readers and UI tests | `accesskit` + `accesskit_windows` |
| Saving PNG pictures | WIC (from GlassFolders `wic.rs`) |

### 4.3 Allowed crates

`windows` and `windows-core` 0.101, `serde` (derive) + `serde_json` 1, `accesskit` 0.25, `accesskit_windows` 0.35. Build: `embed-resource` 3. Tests: `tempfile` 3. `accesskit_windows` uses its own older copy of the `windows` crate; convert handles as in 4.7.

C#: only `CommunityToolkit.Mvvm` and `Microsoft.Data.Sqlite`, in the versions the app has.

### 4.4 Layout

```
rust/
  Cargo.toml        workspace
  PROGRESS.md       log and handover (exists; keep its headings)
  README.md         how to build, run and test
  .gitignore        target/  shots/  bin/  obj/  *.log
  brain/            TaskIsland.Brain.csproj, Compat.cs, Host.cs, Exports.cs, Brain*.cs, Wire.cs
  crates/
    ti-bridge/      loads the DLL; the messages as Rust types; example "scenarios"
    ti-win/         Windows calls: tray, clipboard, file dialogs, monitors, input method
    ti-ui/          drawing, windows, widgets, animation, theme, accessibility
    ti-app/         the program: island, panel, settings, dialogs
  tools/            check.ps1, compare.ps1, names-check.ps1, ui-tests/ (adapted copies)
  installer/        TaskIsland-Rust.iss (Phase 8)
```

`ti-app` uses all; `ti-ui` uses `ti-win`; `ti-bridge` uses none of them.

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

The program file is **`TaskIslandRust.exe`** during the rebuild. Features of `ti-app`:
- `final-identity` (off): the real names and data folder. Only the owner and Opus turn it on, after Gate B.
- `dev-tools` (off): keeps the test options of section 5.3 in a Release build, for measuring. Guard: `#[cfg(any(debug_assertions, feature = "dev-tools"))]`. Both features together must not compile (`compile_error!`).

### 4.5 The bridge

Working code is in `docs/rust/bridge-example/`. Start from it.

**From Rust to C#** (exports of the DLL, UI thread only, UTF-8 JSON):

| Function | Use |
|---|---|
| `ti_init(table, options)` | once, after the two windows exist |
| `ti_call(command)` | do something; results come as events, now or later |
| `ti_query(question) -> answer` | a fast question without side effects |
| `ti_pump()` | after `wake`, or when the one timer fires |
| `ti_message(hwnd, msg, w, l) -> used` | window messages for hotkey, power, session, display, full screen |
| `ti_shutdown()` | last call, saves and closes (new in R6.1, not in the example) |

**From C# to Rust** (the function table): `event(json)`, `wake()` (any thread), `set_timer(ms)`, `ask(question) -> answer` (dialogs, and the few answers the logic needs at once).

**The six bridge rules**
1. **Never call the brain while something is borrowed.** `ti_call` can come back through `ask` and run a whole dialog with its own message loop. Copy what you need, end the borrow, then call.
2. **`event` only puts the message in a queue.** Handle the queue after the call has returned.
3. **State goes one way.** The brain sends a complete picture of the panel (`panel`) after each change; Rust compares it with the last one and animates the difference. Rust never changes that state itself.
4. **No exception and no panic crosses the border.** Every export goes through `Guard`. Handlers in Rust must not panic.
5. **Nobody frees the other side's memory.** Buffers are valid only during the call.
6. **Nothing polls.** No timer runs only to call `ti_pump`.

### 4.6 Code to copy from GlassFolders

From `D:\Rie\Claude\Folder Organizer\rust\crates`, tag `v2.0.1`, with `git show v2.0.1:rust/crates/...`. It is the owner's own code; no licence text needed. Rename `gf_` to `ti_`, remove what TaskIsland does not use, copy the tests that still apply.

| GlassFolders file | Use for |
|---|---|
| `gf-ui/src/window.rs` | see-through window host (changed in R2.3) |
| `gf-ui/src/graphics.rs`, `text.rs`, `geometry.rs`, `anim.rs` | canvas, text, WPF path strings, animation |
| `gf-ui/src/widget/*` | widget tree, `Border`, `Grid`, `Stack`, `ScrollView` |
| `gf-ui/src/controls/{basic,slider,textbox}.rs` | buttons, toggles, slider, one-line text box with IME |
| `gf-ui/src/menu.rs`, `tooltip.rs` | context menus, tooltips |
| `gf-ui/src/dialogs/message_box.rs` | shape of a modal dialog |
| `gf-win/src/{message_window,tray,monitors,clipboard,com,ime,native_menu,wic}.rs`, `shell/dialogs.rs` | the matching Windows parts |

New here, because GlassFolders does not have them: screen-reader support, several-line text box, undo in text boxes, a list that only builds visible rows, a drop-down (combo) box.

### 4.7 Screen-reader support that is known to work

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

The same C# code reads and writes the data, so the format cannot drift. Still true: schema stays at version **5** and **no migration is added**, so the owner can always go back to 1.2.1. Export files, backup names and the log format stay as they are.

### 5.2 Names

| Name | C# and the final build | During the rebuild |
|---|---|---|
| Program file | `TaskIsland.exe` | `TaskIslandRust.exe` |
| Data root without `TASKISLAND_ROOT` | `%LOCALAPPDATA%\TaskIsland` | `%LOCALAPPDATA%\TaskIsland-RustDev` |
| "Test root" in the C# logic (`App.TestRoot`) | only with `TASKISLAND_ROOT` | **always on** |
| Tray text | `TaskIsland — …` | `TaskIsland (Rust) — …` |
| Installer AppId | `39F89B18-992E-4E46-8881-1E8CCC6F1D16` | a new GUID, name "TaskIsland (Rust preview)" |

"Test root" on gives the lock, the pipe and the start-with-Windows value their own names by itself (`Scope` in `App.xaml.cs`, `StartupManager.TestKeyPath`). That keeps the owner's real Run value safe. The options for `ti_init` set it; only `final-identity` turns it off.

If the owner's TaskIsland runs, `Ctrl+Alt+T` is taken and the log says "could not be registered (1409)". That is expected.

Window classes, used by the test scripts: `TaskIsland.Island`, `TaskIsland.Popup` (menus, calendar, tooltips), `TaskIsland.Settings`, `TaskIsland.Dialog`, `TaskIsland.Tray`, `TaskIsland.Notices`.

### 5.3 Command line and test switches

Always: `--startup`. Only with `dev-tools` or a Debug build: every option in `App.xaml.cs` (`LaunchOptions.Parse`) with the same spelling and effect: `--demo`, `--snap`, `--snap-delay`, `--theme`, `--no-mascot`, `--filter`, `--companion`, `--settings`, `--snap-settings`, `--pop-seconds`, `--focus-seconds`, `--reduced-motion`, `--full-motion`. Environment: `TASKISLAND_ROOT`, `TASKISLAND_RUNKEY` (always), `TASKISLAND_UPDATE_URL`, `TASKISLAND_UPDATE_DELAY_SECONDS` (as in `UpdateService.cs`, which has them under `#if DEBUG`: the brain needs the `DEBUG` constant in test builds).

`--snap` must give the same picture as C#: the window content on a blue gradient (`#466EC8` to `#1E378C`, 60°), at the monitor's scale (`SnapAndExit` in `IslandWindow.xaml.cs`).

### 5.4 Allowed differences

Only these: Settings > About "Runtime" says `.NET 10 (native) + Rust <version>`; third-party notices; exact letter smoothing; window class names; the names in 5.2. Anything else goes under "Deviations" in `PROGRESS.md` with a reason.

---

## 6. What happens to each C# file

**Stays, linked into the brain without a change:** all of `TaskIsland.Core`, `TaskIsland.Data`, `TaskIsland.Windows`; from `TaskIsland.App`: `ViewModels/*`, `Logging/FileLogger.cs`, `Services/` ReactionDirector, FocusService, ReminderService, UpdateService, MotionPolicy, SettingsApplier, StartupManager, EfficiencyMode, IslandPositioner, RecoveryCoordinator.

**Rebuilt:**

| C# (lines) | Becomes | Phase |
|---|---|---|
| `App.xaml.cs` 574 (start order, reminder and focus wiring, daily work) | `rust/brain/Brain*.cs`; options and message loop in `ti-app::main` | 1, 2 |
| `Controls`: IslandHost 567, FaceRig 418; `Mascot/Expressions` 140 | `ti-app::island::{host,face,expressions}` | 2 |
| `Controls`: Anim 49, FluentEase 57, ProgressRing 55; `Services/Appearance` 66 | `ti-ui::{anim,ring,theme}` | 2, 3 |
| `Themes`: Dark, Light, Controls 483, FormControls 171, SettingsControls 326 | `ti-ui::{theme,controls}` | 2, 3, 7 |
| `Views`: PanelView 713 + 331, Drag 429, ListSwitcher 128, TaskRow 379 + 368; `Controls`: MiniCalendar 118, PriorityChip 18, SearchHighlight 47, DragLift 238 | `ti-app::panel` | 3, 4 |
| `Views/IslandWindow` 92 + 1457 | `ti-app::island::{window,alert,place_drag,focus_pill}` | 2, 5 |
| `Services`: TrayIconService 180, TrayIconArt 104, StartupFailureDialog 47 | `ti-app::{tray,dialogs}` | 6 |
| `Views`: SettingsWindow 429 + 105, DialogWindow 212; `Controls/SettingsControls` 206; `Services/SettingsLauncher` 63 | `ti-app::{settings,dialogs}` | 7 |

---

## 7. Traps

### 7.1 The border between Rust and C#

1. **Reading the version.** A native DLL has no entry assembly. Without the `Assembly` stand-in the logic believes it is version 0.0.0 and always finds "an update".
2. **Order at start.** Settings logic made before the lists are loaded has no lists. Make it when the Settings window opens, drop it when that closes.
3. **Windows' own animation setting is off on this PC.** The logic then skips row animations and shortens the rest, correctly. Test animations and take moving pictures with `--full-motion`.
4. **`row_leave` needs its answer.** The logic waits for `leave_done` before it goes on; also answer when the panel is closed or the row is not visible. The brain goes on by itself after a second, which would feel slow.
5. **Text positions from C# are UTF-16.** Rust strings are UTF-8. Convert the ranges for the search highlight, and count `MaxLength` in UTF-16.
6. **No reflection in a native build.** No `JsonSerializer` without the generated context, no `dynamic`, no `Activator`. A warning that starts with `IL` is an error that has not happened yet.
7. **Two builds of the same files.** The normal build uses the real WPF types, the brain uses `Compat.cs`. A stand-in must behave like the original, or the logic changes quietly.
8. **A panic in a callback** ends the program without a log line. Look values up with `get`, not `[]`.
9. **Old DLL beside a new program.** `check.ps1` and `compare.ps1` always build and copy the brain first.

### 7.2 Mistakes that happened in the GlassFolders rebuild

1. **Dead tray icon.** The message loop only passed on some message numbers. Every message goes to its window; handle sent messages as well as posted ones.
2. **Lost messages while a menu or dialog was open.** Those run their own loop. Timers, reminders and tray must keep working then.
3. **A late "close" from an old pop-up closed the new one.** Give each pop-up a number and check it.
4. **Windows not made again** after an Explorer restart or a failure at start.
5. **Scale change ignored** (`WM_DPICHANGED`): text, saved text layouts, shadow and position must all follow.
6. **Silent start failure.** Always a log line and a message.
7. **Animation too slow** because it counted frames. Use the clock.
8. **Flash at full size** when a window opened before its first picture was drawn.
9. **Test pictures differed from the app** because they used other code. `--snap` uses the real drawing code.
10. **Missing tooltips.** Every `ToolTip` in the XAML counts.

### 7.3 Special to TaskIsland

- Windows broadcasts (`WM_DISPLAYCHANGE`, `WM_TIMECHANGE`, `WM_SETTINGCHANGE`, `TaskbarCreated`) do **not** reach message-only windows. Use hidden normal windows.
- Lock and unlock need `WTSRegisterSessionNotification`, called by Rust. WPF did this by itself.
- `⏰` and `✓` are drawn in one colour in C#. Do not switch on colour emoji in DirectWrite.
- Use greyscale letter smoothing, never ClearType, on see-through windows.
- Numbers in the pill and footer have equal width (OpenType feature `tnum`).
- The WPF shadow (`BlurRadius` 28) is close to a Gaussian blur; tune the CPU blur against the picture, not by number.
- The window has clear space around the panel. Only the drawn shape reacts to the mouse; the soft shadow must not catch clicks (check how C# behaves there and match it).
- Alt+F4 only closes the panel. Only Exit ends the app.
- A closed island never takes focus from the program the owner types in.
- `MiniCalendar` uses the user's language and first weekday; the due labels are always English.
- `WM_MOUSELEAVE` (0x02A3) is missing in the `windows` crate; GlassFolders defines it itself.

---

## 8. Main numbers (the C# has them all)

**Durations.** Fast 120 ms, Normal 200, open 260, close 180. Reduced motion: Fast and Normal 0, open and close 120. Animations off: all 0. Curves: slow-down `cubic-bezier(0.2, 0, 0, 1)`, speed-up `(1, 0, 0.8, 1)`, applied per key frame.

**Sizes (DIP).** Window 452 × 64 closed, 452 × 600 open. Panel 420 wide, at most 550 high. Small states are drawn at 0.8: Mini 120 × 32, Reaction 232 × 56, Info 200 (setting 160 to 280) × 36, focus 220 × 36 (160 without mascot). Panel corners 24. Small states: height × 0.3 when flush with the top or bottom edge, otherwise half the height.

**Opening.** Old content gone at 30 %, new content from 35 %. Colour changes in the half nearest the small state. Panel content slides 6.

**Shadow.** Blur 28, down 8, strength 0.35 dark and 0.14 light; hidden while the shape moves.

**Reminder.** Pulse: ring grows 1 → 1.12 and fades, 600 ms, twice. Border `#FF3B30`, line 2.5, blinks every 450 ms. Shown 5 s, 10 s with buttons.

**Face.** Frame 240 × 64, eyes at (86, 32) and (154, 32), mouth (120, 42), extra (220, 14). Parts shrink to 0.6 in 80 ms, new ones grow in 120 ms.

**Rows.** At least 52 high (38 compact). Enter: 200 ms from −8. Delete: 180 ms, height to 0.6. Slide out: 220 ms, 48 to the right. Lifted row scale 1.03, chip 1.05, source 20 % visible.

**Waits.** Hover to Info 400 ms, peek 600 ms (400 without mascot), ticked row stays 2 s, undo 5 s, notice 6 s, tuck 500 ms, slider save 300 ms, recovery 750 ms then +2 s and +6 s, full-screen check 300 ms, Efficiency mode after 10 s.

---

## 9. Parity list (fill in at R8.5)

Status per line: `script`, `test`, `picture`, `needs-owner-check` or `missing`.

**Data:** opens C# data and back · upgrade from 1.1.0 with safety copy · newer database refused · backups, restore, broken file kept · export and import 1 and 2 · reset
**Tasks:** add · typed dates · priorities · lists (new, rename, colour, move, delete) · edit, notes, steps · repeat · tick, stay, next one · delete, undo twice · reorder by mouse and keys · Today · search with highlight · clear completed
**Island:** all 12 faces · companion · sleepy · hover, peek, click · focus pill · reminder pill with buttons and queue · blinking border · tuck · auto-collapse · drag to place on all edges · opens upwards · click-through
**Windows:** tray · hotkey · start with Windows · single instance · sleep, lock, display and scale change · Explorer restart · full-screen apps · Alt+F4 · second monitor · Efficiency mode
**Settings:** every row on six pages, live · dialogs · shortcut box · update check and question · light, dark, follow Windows · accent colour · opacity · row size
**Quality:** keyboard only · Narrator reads names · Chinese typing · 100, 125, 150, 200 % scale · reduced motion · targets of section 1 · no warnings

---

## 10. UI test scripts

Copies go in `rust/tools/ui-tests/`; the originals stay as they are. In the copied `uia.ps1`, take the program path from a parameter or `TI_EXE` (default: `rust\target\debug\TaskIslandRust.exe`), and change the filter `Popup*` to `*Popup*`. Scripts that look for `HwndWrapper*` or `WindowsForms*` windows use the names in 5.2. Change only what the different program forces you to change; what a script expects stays the same.

- One script at a time. They show windows on the owner's screen.
- `chipdrag`, `rowdrag` and `dragplace` move the real mouse, `p4d` covers the screen, `p4e` restarts Explorer. Ask the owner before each run of these and keep them for the end of a phase.
- When a script fails, first run the original with the C# app. If that fails too, the script or the PC is the cause; write it down.

---

## 11. After Gate B (not for Sonnet)

The owner and Opus review the branch and do the owner checks. If approved: turn on `final-identity`, name the file `TaskIsland.exe`, use the real installer AppId (and remove the old .NET files on upgrade), test the upgrade from 1.2.1 on a copy of real data, and release as 2.0.0. Going back to 1.2.1 stays possible because the database is the same. Until then the C# app is the product.

---

## 12. Texts to paste

In Claude Code, open a new session in `D:\Rie\Claude\TaskIsland`, choose **Sonnet 5.6** and effort **Medium**. Use a new session for each row of the session table in `RUST-BUILD.md`. The same text works every time:

> Continue the TaskIsland rebuild (Rust and C#) on the local branch `rust-rebuild`. Read `CLAUDE.md`, `rust/PROGRESS.md` and `docs/PLAN-RUST-REBUILD.md` sections 1 to 5 and 7. Then do the next unfinished session from the table in `docs/RUST-BUILD.md`, step by step, reading only the steps of that session. Commit locally after every step and never push. Stop at the end of the session. Then tell me in plain words what works, what you tested, what failed or was assumed, and what you did not test.

**Review with Claude Opus 5.6 (at Gate A, the Midway check and Gate B):**

> Review the local branch `rust-rebuild` of `D:\Rie\Claude\TaskIsland` against `docs/PLAN-RUST-REBUILD.md` and `docs/RUST-BUILD.md`. Read `rust/PROGRESS.md` and the newest report in `docs/rust/`. Check: nothing outside `rust/` and `docs/rust/` changed since the plan's commit; the six bridge rules (section 4.5); every stand-in in `Compat.cs` against the WPF type it replaces; rules written twice; each trap in section 7; the pictures side by side; the measurements, measured again. Look for bugs the checks miss. Then list what I must check myself.
