# TaskIsland with Rust and C#: build guide

For Claude Sonnet 5.6 at medium effort. [PLAN-RUST-REBUILD.md](PLAN-RUST-REBUILD.md) ("the plan") holds the goal, the rules, the architecture and the contract. This file says **how**, step by step. Checked against the C# code of 1.2.1 (`bf51c5a`, 719 + 243 test cases green) and the working `docs/rust/bridge-example/` on 2026-12-23.

## How to use this file

1. Read the plan's sections 1 to 5 and 7, then [`rust/PROGRESS.md`](../rust/PROGRESS.md), then **only your session's steps** here.
2. One session of the table below per chat. Do the steps in order. One local commit per step, no push.
3. **Open** lists the files to read before writing code. Paths are under `src/TaskIsland.App/` unless they say otherwise. Search for names, because line numbers drift.
4. Signatures, messages and names in code blocks are **decided**; use them as written. Other names are yours to choose.
5. The C# file is the specification. Rebuild what it does, including odd cases that a comment explains. Add nothing it does not do.
6. A step is finished when **Done when** really passed, `check.ps1` says `ALL GREEN`, `PROGRESS.md` is updated and the step is committed.
7. ★ marks steps where a small mistake loses data or breaks the island. Before committing one, read the whole diff again, line by line, against its **Traps**, and write "★ re-read" in the Notes column.

### Stop and ask the owner when

- the C# code differs from what this guide says and the difference matters for the step;
- you would need another crate or package, a change in `src\`, or a decided signature does not work;
- a script needs the real mouse, covers the screen or restarts Explorer (plan, section 10).

Do not stop for anything else. Choose the option closest to the C# and note it in `PROGRESS.md`.

### Sessions

| Session | Steps | Result |
|---|---|---|
| 1 | R0.1 to R0.3 | Both halves build together, reference pictures exist, GlassFolders code copied |
| 2 | R1.1 to R1.3 | The brain starts as the app does and sends the panel |
| 3 | R1.4 to R1.7 | All commands, settings, dialogs; native build gives the same answers |
| 4 | R2.1 to R2.3 | Colours, animation, window |
| 5 | R2.4 to R2.8, **Gate A** | The resting island with faces. **Opus review** |
| 6 | R3.1 to R3.4 | Buttons, focus, text boxes |
| 7 | R3.5 to R3.8 | Scrolling, list, menus, gallery |
| 8 | R4.1 to R4.3 | Panel, quick add, rows |
| 9 | R4.4 to R4.6 | Edit form, bars, cards |
| 10 | R4.7 to R4.8, **Midway check** | Drag, keys. **Opus review** |
| 11 | R5.1 to R5.4 | Reactions, mouse, open and close, reminder pill |
| 12 | R5.5 to R5.7 | Focus pill, drag to place, quiet at rest |
| 13 | R6.1 to R6.4 | Exit, tray, start errors, recovery |
| 14 | R7.1 to R7.3 | Settings window, pages, dialogs |
| 15 | R7.4 to R7.5 | Data page, update check |
| 16 | R8.1 to R8.5, **Gate B** | Installer, measurements, report. **Opus review** |

If a session gets too long, stop after a finished step and write the handover. The next chat goes on from there.

### Showing that something looks right

Every step with something visible ends like this:
1. Run `rust/tools/compare.ps1` for the pictures the step names.
2. **Open the side-by-side picture with the Read tool** and compare: position, size, colour, font weight, spacing, corners, missing parts.
3. Write in the Notes column what you saw, for example "panel dark: same, except chip text 1 px lower".

"The picture was created" is not a check.

---

## Phase 0. Setup

### R0.1 Both halves build together

**Open:** `docs/rust/bridge-example/` completely (about 900 lines, the base of this rebuild), `app.manifest`, `TaskIsland.App.csproj`, `Directory.Build.props` (repo root).

**Do**
- Run `docs/rust/bridge-example/run.ps1` first. It must end with `RESULT failed=0`. If it does not, stop: the PC is not ready.
- Create the layout, profiles and features of the plan's section 4.4. `resolver = "3"`, shared versions in `[workspace.dependencies]`.
- `rust/brain/`: copy `TaskIsland.Brain.csproj`, `Compat.cs`, `Host.cs`, `Exports.cs` from the example. Set `<Src>` to `..\..\src\`. Add the property `TestBuild`: when it is `true`, the constant `DEBUG` is defined (the linked files have test switches under `#if DEBUG`).
- `ti-app`: icon, version information (company RieSources, product TaskIsland, version from Cargo) and manifest with `embed-resource`; `#![windows_subsystem = "windows"]`; `main` may exit at once.
- `rust/tools/check.ps1`: builds the brain (test build) to `rust\target\brain`, copies both DLLs beside the debug program and the examples, then runs `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and the bridge scenarios (from R1.1). Stops at the first error, else prints `ALL GREEN`. `-Full` also runs `dotnet build TaskIsland.sln -c Debug --nologo` and the two test projects. `-Release` builds both halves for release.

**Traps**
- The AOT linker looks for `vswhere.exe` on the `PATH`; see the example's `run.ps1`.
- The brain and `dotnet build` of the solution share the `obj` folders of `src\TaskIsland.Core`, `.Data` and `.Windows`. Never run both at the same time.
- The manifest needs the Common Controls 6 dependency as well as everything from the C# one (PerMonitorV2, `asInvoker`, `supportedOS`).
- `rust/.gitignore` must exist before the first build. Commit `Cargo.lock`.

**Done when:** `check.ps1 -Full` is green; `(Get-Item rust\target\debug\TaskIslandRust.exe).VersionInfo` shows name, company and version; `git status` shows only files under `rust\`.

### R0.2 Reference pictures

**Open:** `Views/IslandWindow.xaml.cs` (`SnapAndExit`, `RunDemo`), `App.xaml.cs` (`LaunchOptions`), `tools/ui-tests/seed.py`, `tools/ui-tests/readme_shots.ps1`.

**Do:** write `rust/tools/compare.ps1` with `-Only <name,…>` and `-CSharpOnly`:
1. Build the C# Debug app and the Rust app once.
2. Make a temporary root, start the C# app once with `--startup` to create the database, stop it by Id, fill it with `seed.py`.
3. For each picture: copy the root twice, run C# and Rust with the same options, `--full-motion` and `--snap`, save `C#`, `Rust` and side by side in `rust/shots/`.
4. Print the size in pixels of both and the average colour difference.

Picture list: `mini`, `info`, `peek`, `sleepy`, the 12 `face:` names, `panel`, `edit`, `newlist`, `deletelist`, `calendar`, each Dark and Light where it matters, `info` and `panel` with `--no-mascot`, and the six `--settings` pages.

**Traps**
- Windows PowerShell 5: save the script as UTF-8 with BOM, or use only plain letters.
- Set `TASKISLAND_ROOT` for each process start, never permanently. Refuse to run when it is empty.
- Stop processes by the Id you got from `Start-Process -PassThru`, never by name.
- Labels depend on today's date: make both pictures in the same run. One picture takes about 3.5 s; run up to 3 at a time, each with its own root.

**Done when:** all C# pictures of the list exist in `rust/shots/`, you opened `panel`, `edit` and one settings page, and they show the made-up tasks ("Renew car insurance", "Finish project report").

### R0.3 Copy the GlassFolders code

**Do:** copy the files of the plan's section 4.6 with `git -C "D:\Rie\Claude\Folder Organizer" show v2.0.1:rust/crates/<file>`. Rename, cut out what is not needed, keep the tests that still apply.

| It depends on | Do this |
|---|---|
| `gf_core::glass`, wallpaper, `glass/`, `label_ink` | remove |
| `gf_core` animation settings in `anim.rs` | remove `AnimationService` and its categories; keep `Track` and `Animator` (changed in R2.2) |
| `gf_core::layout::RectInt` in `menu.rs`, `tooltip.rs` | a small struct `PixelRect` in `ti-win` |
| `gf_win::desktop::monitor_for_rect` | move that one function to `ti_win::monitors` |
| theme colours | keep a placeholder; replaced in R2.1 |

**Traps:** never edit or build inside the GlassFolders folder. Do not "improve" the copied code now.

**Done when:** no `gf_` or `GlassFolders` in `rust/crates`; `check.ps1` is green with the kept tests.

---

## Phase 1. The bridge

No window with a picture yet. Everything is checked by **scenarios**: `ti-bridge/examples/scenarios.rs`, grown out of the example's `main.rs`. It uses a new temporary root each time, one hidden window and a real message loop, and prints `ok` or `FAIL` per check.

### R1.1 ★ The connection

**Open:** `docs/rust/bridge-example/host/src/bridge.rs` and `main.rs`, `brain/Host.cs`; plan sections 4.5 and 7.1.

**Do:** `ti-bridge` from `bridge.rs`: `Bridge` (a `Copy` struct of function pointers), and the messages as Rust types:
```rust
#[derive(Serialize)]   #[serde(tag = "cmd", rename_all = "snake_case")] pub enum Command<'a> { Add, Tick { id: i64, on: bool }, … }
#[derive(Serialize)]   #[serde(tag = "q",   rename_all = "snake_case")] pub enum Question<'a> { … }
#[derive(Deserialize)] #[serde(tag = "ev",  rename_all = "snake_case")] pub enum Event { Ready, StartFailed { text: String }, Panel(Box<Panel>), … }
#[derive(Deserialize)] #[serde(tag = "ask", rename_all = "snake_case")] pub enum Ask { … }
```
An event that cannot be read is written to the log and skipped. `Exports.cs`, `Brain.cs` and `Wire.cs` become separate files.

**Traps**
- The order of fields in `HostTable` is the same on both sides, or every call goes to the wrong function.
- `wake` posts at most one message at a time: keep an atomic flag, clear it **before** `ti_pump`.
- `SetTimer` with 0 ms becomes 10 ms; that is fine. Never loop until the timer is due.
- `ti_pump` can be called again from inside itself (dialog with its own loop). Do not guard against it with a "busy" flag that swallows the call.
- A command before `ready` waits in a Rust queue.

**Done when:** the 14 checks of the example pass as scenarios, plus: a broken JSON text, an unknown command and an exception in a command each leave a log line and a working program; `wake` from another thread 1,000 times quickly loses nothing.

### R1.2 ★ Start as the app does

**Open:** `App.xaml.cs` from `OnStartup` to the end of `PruneExpiredPreDeleteBackups`, `Services/StartupFailureDialog.cs`, `src/TaskIsland.Windows/SingleInstance.cs`.

**Do:** `Brain.Start.cs` with the C# order of steps. No `ServiceProvider`: plain `new`, as in the example. Options of `ti_init`:
```json
{ "root": "…", "test_root": true, "version": "2.0.0", "hwnd": 0, "notice_hwnd": 0, "startup": false,
  "debug": { "theme": null, "no_mascot": false, "filter": null, "companion": null, "pop_seconds": null, "focus_seconds": null,
             "reduced_motion": false, "full_motion": false } }
```
`ti_init` returns 0 = goes on, 1 = failed, 2 = another TaskIsland was asked to open, exit now. Then daily backup, hourly clean-up, first run, reminders and focus wiring as in C#. A second start sends the event `open`. The start failure question goes through `ask` (`start_failure` → `open_folder`, `restore`, `exit`).

**Traps**
- The lock comes before the log and the database.
- `test_root` is always true in this phase; `App.TestRoot`, the lock's scope and `StartupManager.ApplyOnLaunch` follow it. Check the owner's real Run value before and after.
- `App.Assembly.Version` is set before `UpdateService` and the settings logic are made.
- `RestoreAsync` of the focus timer and `reminders.Start` come after the first load.
- In C#, `ShowReminderAlert` answers at once whether the pill is used. Here that is `ask` with `{"ask":"alert",…}` → `{"shown":bool}`. Rust answers from its window state and must not run a message loop for this one.

**Done when:** scenarios: first start creates the database and the "first run" settings; second start gives 2 and the first one gets `open`; the 1.1.0 test database (`tests/TaskIsland.Data.Tests/Fixtures/`, copied) is upgraded with a safety copy; a damaged database file asks, and "restore" keeps the broken file; the log has the same lines in the same order as the C# app (compare two logs).

### R1.3 ★ The panel message

**Open:** `Views/PanelView.xaml`, `Views/TaskRow.xaml` (every `{Binding …}`), `ViewModels/IslandViewModel*.cs`, `TaskItemViewModel.cs`, `ListChipViewModel.cs`, `WeekCardViewModel.cs`, `StepRowViewModel.cs`, `StepDraftViewModel.cs`.

**Do:** `Wire.cs` with one record per part, and the same in `ti-bridge`:

| Record | Holds |
|---|---|
| `Panel` | pill, header, chips, filter, scope, quick add, typed date, footer, progress, empty texts, search, `rows`, bars, `edit`, `card` |
| `Row` | every bound property of `TaskItemViewModel` except the edit part, colours as `#RRGGBB`, `highlight` ranges, `play_enter`, steps |
| `EditForm` | the edit part of the row being edited, with choices and errors |
| `Card` | one of: list editor, delete list, confirm, week |
| bars | undo, notice (text, error, action), reminder (text, buttons), focus |

Rule: **every `{Binding X}` of the two XAML files has its field.** Write the table "binding → field" into `rust/brain/BINDINGS.md`. Mark as changed on every `PropertyChanged` and `CollectionChanged`, also of rows, chips, steps, the edit form and the open card; send once after each call (`Flush`).

**Traps**
- `PropertyChanged` handlers added to a row are removed when it leaves, or old rows live forever.
- Nested collections (`EditSteps`, `ListChoices`, `Swatches`) need their own handlers.
- `play_enter` is read once: set it to false after sending, as `TaskRow.xaml.cs` does.
- Highlight ranges come from `TaskSearch.Matches`, called in the brain.
- Nothing is sent when nothing changed. Count it in a scenario.

**Done when:** a small Python script lists all bindings of the two XAML files and shows none missing in `BINDINGS.md`; scenarios check add, edit with steps, search with accents ("cafe" finds "café"), Today with headings, week card; 500 tasks: the message takes under 15 ms from the change to the parsed Rust value (Release).

### R1.4 ★ Commands and questions

**Open:** `Views/PanelView.xaml.cs`, `PanelView.Drag.cs`, `PanelView.ListSwitcher.cs`, `TaskRow.xaml.cs`, `HandlePanelKey` in `Views/IslandWindow.xaml.cs`; every `[RelayCommand]` in the view models.

**Do:** one command per thing the views call. Rows, lists and steps are named by id (steps being edited by index). Questions without side effects: `place` (rectangles from `IslandPositioner`), `snap` (drag to place), `group_ids`, `can_move_list`, `list_name`. Texts are sent as `new_title`, `search_text`, `edit_text {field, text}`, `step_text {index, text}`, `list_editor_name`.

**Traps**
- An id that no longer exists is ignored with a log line. A click can arrive after the row is gone.
- Setting `IsCompleted` is the way to tick, as the check box does; do not call the repository.
- Commands that wait (`async`) return before they are done. The result is the next `panel` message.
- `CancelTransientUi`, `PanelOpened` and `EndSearch` are called by the window, not by the panel. They are commands too.

**Done when:** a script lists all relay commands and public methods that the views use and shows the command or question for each; a scenario uses every one at least once, among them two deletes and two undos, tick and untick within 2 s, a repeating task, a deleted selected list.

### R1.5 The island's messages

**Open:** `Services/ReactionDirector.cs`, `Services/SettingsApplier.cs`, `Services/RecoveryCoordinator.cs`, the event handlers in `Views/IslandWindow.xaml.cs` (`OnReactionStarted` to `OnLifeTick`).

**Do:** events `face` (reaction, small, ended), `sleepy`, `life` (companion move), `motion` (reduced, animations on), `settings` (all keys of `AppSettings.ToDictionary()`), `appearance`, `window` (what to do), `tray`, `notify` (tray balloon), `alert` (via `ask`), `shake`, `focus_search`, `open`, `exit`. Commands `window_state` (visible, paused, hidden, full screen, expanded), `suppress` (reason, on), `request_face`, `alert_action {index}`, `notify_clicked`, `toggle_pause`.

**Traps:** the C# window sets suppression reasons itself (`PanelOpen`, `Hidden`, `Paused`); the Rust window must send each of them. `window_state` is sent before anything that reads it (recovery log, full-screen check).

**Done when:** scenarios: random pop with `pop_seconds`, sleepy, a reminder for a task due in 2 s gives `ask alert` and its "Done" button works, a focus of 3 s finishes, lock and unlock.

### R1.6 Settings and dialogs

**Open:** `ViewModels/SettingsViewModel*.cs`, `Views/SettingsWindow.xaml` (bindings), `Views/DialogWindow.cs`.

**Do:** command `settings_open` makes the settings logic and sends `settings_page` messages (all values, choices, texts, busy state, list rows) until `settings_close` flushes and drops it. `set {key, value}` for each row, plus a command for each button. All dialogs through `ask`, as in `Compat.cs`.

**Traps:** make it after the first load. `FlushPending` runs on close. During an `ask` the same settings logic can be called again; the C# already has a `Busy` value, so send it. Unhook its events when it closes.

**Done when:** scenarios change every row of the six pages, restart the brain and find the value again; export, import with merge and with replace, backup, restore, reset; closing gives the memory back (open and close 50 times, growth under 1 MB).

### R1.7 ★ The native build gives the same answers

**Do:** `rust/tools/parity/`: a small C# console program that links the same files and is run normally with `dotnet run`, and the same list of questions through the DLL. About 300 inputs: typed dates, due labels, repeat rules, search with accents and Chinese, JSON export of one database, calendar month and day names, sorting of names, number and date texts in settings, a check of the error sentences.

**Traps:** dates depend on now; use one fixed clock in both. Compare text exactly.

**Done when:** no difference; `git diff bf51c5a -- src` shows nothing; `check.ps1 -Full` is green.

---

## Phase 2. The resting island

### R2.1 Colours and fonts

**Open:** `Themes/Dark.xaml`, `Themes/Light.xaml`, the brushes at the top of `Themes/Controls.xaml`, `Services/Appearance.cs`, `Views/SettingsWindow.xaml.cs` (backdrop).

**Do:** `ti_ui::theme::Theme`, one plain struct with a field per XAML key (snake_case, XAML key in a comment), `Theme::dark()`, `Theme::light()`, `with_accent(Color)`. Fonts: first installed of the C# list, for text, display and icons.

**Traps:** XAML colours are `#AARRGGBB`. Accent rules (hover, pressed, soft, text on accent) are in `Appearance.cs`. Three gradients of the mascot are not flat colours.

**Done when:** a test reads both XAML files as text and compares every colour.

### R2.2 Animation

**Open:** `Controls/Anim.cs`, `Controls/FluentEase.cs`, `Services/MotionPolicy.cs`.

**Do**
```rust
pub enum Ease { Linear, Decelerate, Accelerate, SineInOut }
impl Animator {
    pub fn to(&mut self, key: AnimKey, to: f64, dur: Duration, ease: Ease, now: Instant);      // starts from the current value
    pub fn keys(&mut self, key: AnimKey, frames: &[(f64 /*ms*/, f64)], ease: Ease, now: Instant);
    pub fn stop(&mut self, key: AnimKey, value: f64);
    pub fn value(&self, key: AnimKey) -> f64;
    pub fn tick(&mut self, now: Instant) -> Vec<AnimKey>;   // finished ones; the owner then runs what comes next
    pub fn is_active(&self) -> bool;
}
```
One 10 ms window timer per window, started when `is_active()` becomes true and stopped when it becomes false.

**Traps**
- Values come from `now - start`, never from counting ticks. The first frame shows time zero.
- A new `to` on a running key starts from the value on screen, without a jump.
- In `keys` the curve applies to each part between two frames.
- `now` is a parameter, so tests need no waiting. No closures stored in animations; finished keys are returned.
- Duration zero sets the end value at once and still reports "finished".

**Done when:** tests cover the curves, take-over in the middle, a very late frame, key frames, zero duration, and durations that are zero or short because the brain says so (event `motion`).

### R2.3 ★ Window host

**Open:** copied `window.rs`; `src/TaskIsland.Windows/WindowStyler.cs`, `Dwm.cs`; plan sections 4.2, 4.5 and 7.3.

**Do**
```rust
impl LayeredWindow {
    /// Position, size and picture change together: one UpdateLayeredWindow call with pptDst, psize and the new bitmap.
    pub fn place(&self, bounds: PixelRect) -> Result<()>;
}
pub struct FramedWindow { … }    // normal window with title bar; same WindowHandler; copies the bitmap in WM_PAINT
```
- Keep `WindowHandler`; add `fn accessibility(&mut self) -> Option<TreeUpdate>` for R2.8.
- A paint request during a paint is remembered, not run inside.

**Traps**
- `SetWindowPos` followed by a separate picture update makes the island jump. That is why `place` exists.
- Reuse the bitmap while the size stays the same. Free the old one when it changes.
- `UpdateLayeredWindow` can fail while the PC is locked or the display is off: log once, keep the state dirty, draw again at the next event.
- `D2DERR_RECREATE_TARGET`: throw away the target **and** everything made from it.
- `WM_DPICHANGED`: rebuild text layouts, shadow and bitmap, then place again.
- Text on clear windows uses greyscale smoothing.
- Any Windows call that can send messages runs after the borrow of the handler has ended.

**Done when:** a test on a hidden desktop (the copied helper) calls `place` 200 times with changing sizes and checks window rectangle, bitmap size and that the GDI handle count stays level; `alpha_at` is 0 outside the shape.

### R2.4 ★ Island shape

**Open:** `Controls/IslandHost.cs` completely.

**Do:** `island::host::IslandHost`, a direct port: `Look` with the 12 fields, `target`, `animate_to`, `render`, `show_shadow`, `pulse`, `start_alert_border`, `set_edge` and so on. The drawing order is: glow, shadow, body, panel body, gloss, clipped content, outline, then pulse and alert border.

**Traps**
- Design sizes are multiplied by 0.8 for all small states, not for the panel.
- The flat side is made by letting the rounded shape stick out of the window by its radius. Keep that; do not draw special corners.
- Colours fade in only half of the time (`p / 0.5` when opening, `(p - 0.5) / 0.5` when closing); position and size use the whole time.
- When a new move starts during a running one, it starts from the current `Look`, and the old "finished" action must not run (`_generation`).
- The panel's body opacity is the owner's setting (0.70 to 1.00), so the desktop shows through.
- The shadow is drawn only while still and is cut out under the panel; otherwise it makes the panel darker.
- Shadow picture: make it once per size, colour strength and scale; release it when the panel closes.

**Done when:** tests compare `target` and three points in between with numbers worked out from the C# for each state and edge; the pictures come with R2.7.

### R2.5 Face

**Open:** `Controls/FaceRig.cs`, `Mascot/Expressions.cs`, `Mascot/Expression.cs`; `docs/design/mascot-faces.html` for the intended look.

**Do:** port parts with their separate pose, micro and swap transforms. Path strings are copied word for word and read by the copied path parser. Port `Show`, `ShowMini`, `PlayLife`, `PlayMicros`, `StopMicros` and `_busyUntil`.

**Traps**
- Transform order matters: compare how `AddPart` nests them.
- The glow is two wide, faint lines behind each part, not a blur.
- `StopMicros` returns every micro value to its rest value, or the next face starts crooked.
- Each path becomes a Direct2D geometry once and is kept.

**Done when:** all 12 faces, both Mini versions and one picture in the middle of a face change are drawn without error in a test; the comparison comes with R2.7.

### R2.6 Position and styles

**Open:** `Services/IslandPositioner.cs`, `src/TaskIsland.Windows/WindowStyler.cs`, `MonitorService.cs`.

**Do:** ask the brain with `place`; use `WindowStyler` as the list of styles. **Traps:** do no arithmetic here, `IslandPositioner` and `ScreenRules` already decide. The resting size (Mini, or Info without the mascot) decides the place, not the size at the moment; the C# takes care of it. `WS_EX_NOACTIVATE` is on while closed and off while open.

**Done when:** the log lines with the rectangle are the same in both apps for the settings top middle, left edge, bottom edge and free.

### R2.7 Start, log, pictures

**Open:** `App.xaml.cs` (`OnStartup`, `LaunchOptions`), `SnapAndExit` and `RunDemo` in `Views/IslandWindow.xaml.cs`.

**Do:** `main.rs`: options, the two hidden windows, `ti_init`, message loop. All options of the plan's section 5.3 are recognised now; those without a feature yet do nothing. `--snap` takes the picture from the real window drawing. A panic hook writes a line to `<root>\Logs\crash-rust.log` and shows a message box. If the DLL is missing or `ti_init` fails, a message box says so.

**Traps:** `--snap` puts the picture on the blue gradient at the monitor's scale and ends the program by itself. Unknown options are ignored as in C#.

**Done when:** the pictures `mini`, `info`, `sleepy`, the 12 faces and `info` with `--no-mascot` were opened and compared: same size, positions within 1 pixel, colours within 3 of 255 away from edges.

### R2.8 Screen-reader base

**Do:** the wiring of the plan's section 4.7 as `ti_ui::access`. Widgets describe themselves:
```rust
pub struct AccessNode { pub id: WidgetId, pub role: Role, pub name: String, pub help: String, pub value: Option<String>,
                        pub toggled: Option<bool>, pub bounds: Rect, pub enabled: bool, pub focused: bool }
// in trait Widget:
fn access(&self, out: &mut Vec<AccessNode>) {}
```
Actions from a screen reader arrive as a posted message and go through the same code as a click or key.

**Traps:** ids stay the same while a widget lives. Send no update when nothing changed. Bounds are in pixels of the window, not DIP.

**Done when:** a PowerShell check with UI Automation finds the island by its C# name.

### Gate A: STOP

Three checks: (1) the pictures of R2.7; (2) a click 20 pixels beside the pill reaches the window underneath (`WindowFromPoint`, see `UI6` in `docs/TESTING.md`); (3) `--demo cycle:50 --full-motion` with an empty panel, Release build with `dev-tools`: at least 55 frames a second while moving, memory growth under 3 MB.

Write `docs/rust/GATE-A.md`: measurements next to the plan's section 1, a few side-by-side pictures (made-up tasks only, in `docs/rust/samples/`), what differs, what is risky. Commit, set Gate A to `waiting-for-owner`, stop.

---

## Phase 3. Controls (`ti-ui`)

Styles are in `Themes/Controls.xaml`, `FormControls.xaml` and `SettingsControls.xaml`. For each style read the setters, the template **and every trigger** (hover, pressed, checked, focused, disabled). Sizes are never guessed.

### R3.1 Buttons and chips

**Styles:** `IconButton`, `SmallIconButton`, `PillButton`, `PillButtonPrimary`, `PrimaryRoundButton`, `BareButton`, `TextButton`, `PrimaryTextButton`, `DangerTextButton`, `ChoiceChip`, `SwatchButton`, `DayButton`, `SegmentButton`, `ListChip`, `ListDropdownButton`, `ListMenuItem`, `RoundCheck`; also `Controls/PriorityChip.cs`, `ProgressRing.cs`.

**Do:** one `Button` widget with a `ButtonStyle` value per XAML style, plus `RoundCheck`, `PriorityChip`, `Ring`. Widgets report what happened with a value, not with stored closures:
```rust
pub struct Clicked(pub ActionId);      // collected in EventCtx.actions, read by the window after the event
```

**Traps:** a click counts when the button is released over the same widget. Icons are characters of the icon font; copy the codes from the XAML. Hover colours change at once unless the style animates them.

**Done when:** a test for each style checks its size and its colour in each state.

### R3.2 Keyboard focus

**Do:** Tab, Shift+Tab, Enter and Space, arrow keys inside radio groups. The ring (`AccentFocusVisual`) shows only after keyboard use.

**Traps:** when the focused widget disappears, focus moves to a sensible neighbour and never stays on nothing. `Focusable="False"` and `IsTabStop="False"` in the XAML count.

**Done when:** tests for order, wrap-around, hidden widgets and a removed focused widget.

### R3.3 Text box

**Open:** copied `textbox.rs`; styles `QuickAddBox`, `FieldBox`.

**Do:** add undo and redo, double-click word selection, drag selection with scrolling, cut, copy, paste menu, maximum length in UTF-16 units, `on_preview_key` so that owners can take Enter, Esc or arrows first.

**Traps**
- The caret moves by visible characters (emoji with several parts, accents), never into the middle of one. Ask DirectWrite for clusters.
- Typing a run of letters is one undo step; a paste is its own.
- Pasted line breaks become spaces in one-line boxes.
- During IME input show the unfinished text, and do not treat Enter as "add task".
- `AltGr` arrives as Ctrl+Alt; it must still type its character.

**Done when:** tests for each of these with "aé👨‍👩‍👧买" as text. IME is `needs-owner-check`.

### R3.4 Notes box

**Do:** `TextArea` on the same editing code: wrapping, lines, Up and Down keep the column, Home and End per visible line, grows from 52 to 96, then scrolls to the caret.

**Traps:** WPF stores line breaks as `\r\n`; keep what is stored and store `\r\n`. Ctrl+Enter and Esc go to the edit form.

**Done when:** tests for wrap, column keeping, growing and stored line breaks.

### R3.5 Scrolling

**Styles:** `ThinScrollBar`, `OverlayScrollViewer`.

**Traps:** small wheel steps from touchpads add up; do not round each one. The wheel over the chips scrolls sideways (`Chips_MouseWheel`). The thumb has a smallest size. When content shrinks, the offset is corrected.

**Done when:** tests for wheel sums, thumb drag, and shrinking content.

### R3.6 ★ Row list

**Do**
```rust
pub struct VirtualList<K: Copy + Eq> { … }     // K = row key
pub trait RowSource<K> { fn keys(&self) -> &[K]; fn build(&mut self, key: K) -> Box<dyn Widget>; }
```
Keeps measured heights per key, an estimate for unmeasured rows, builds only visible rows and a few around them, keeps the first visible row in place when something above changes, `scroll_into_view(key)`.

**Traps:** a row with focus or an open edit form is kept even when it scrolls out of view. Heights change when the width, scale, row size setting or text changes. 500 rows must not be measured at once.

**Done when:** tests with 500 rows of different heights: jump to the end and back, insert above, remove, change a height, focus kept; and a count proving that fewer than 30 rows were built.

### R3.7 ★ Pop-ups

**Open:** copied `menu.rs`, `tooltip.rs`; the `Popup` and `ContextMenu` parts of `Views/PanelView.xaml`, `Controls/MiniCalendar.xaml` and `.cs`.

**Do:** `PopupWindow` (see-through, class `TaskIsland.Popup`), used by context menu, drop-down, list menu, calendar and tooltip. Placement stays on the monitor and flips when there is no room. Every pop-up has a number; events from an old number are ignored.

**Traps**
- Opening a pop-up must not count as "clicked outside" and close the panel.
- A click outside closes the pop-up and must not also press what is under it, where WPF does it that way. Try the C# app to see.
- Menus must not stop timers, reminders or the tray. Run them on the normal message loop, not on a separate one.
- Tooltips never take focus and never catch clicks.
- Calendar names and the first weekday come from the Windows language.

**Done when:** tests for placement at all screen edges, old numbers, keys (arrows, Enter, Esc, letters as in WPF menus), and the calendar for February in a leap year with weeks starting on Sunday and on Monday.

### R3.8 Gallery

**Do:** `--demo gallery` with every control in every state, Dark and Light.

**Done when:** you opened both pictures and compared each control with the C# panel, edit and settings pictures; differences are fixed or listed.

---

## Phase 4. Panel (`ti-app::panel`)

`Views/PanelView.xaml` is numbered in comments (1 Header … 7 Empty state). Port margins, row heights and visibility rules from it, not from pictures. The panel is a widget tree built once and updated from the `panel` message; clicks and keys become commands (R1.4). Compare the new message with the last one: that tells what to animate.

### R4.1 Frame, header, lists

**Open:** `Views/PanelView.xaml` (up to line 290), `PanelView.xaml.cs`, `PanelView.ListSwitcher.cs`.

**Traps:** width 420, height up to 550 or less when the monitor gives less. The panel is measured **before** the island opens. The header face has its own small shell. A new width or scale means a new layout.

**Done when:** pictures `panel` Dark and Light, chips and drop-down style, compared down to the quick-add line.

### R4.2 Quick add

**Open:** `PanelView.xaml` "3. Quick add" and the typed-date line; `PanelView.xaml.cs` (`Shake`, `QuickAdd_KeyDown`, `QuickAddList_Click`).

**Traps:** the text is kept when adding fails. The list button is visible only in All and Today. Every change of the text goes to the brain (`new_title`), which answers with the typed-date line and the Focused face. Put text from the brain into the box only when it differs from what is there, or the caret jumps.

**Done when:** picture with a typed date ("Call Ali tomorrow 3pm"); the adapted `uia.ps1` can add a task by names only.

### R4.3 ★ Task rows

**Open:** `Views/TaskRow.xaml`, `TaskRow.xaml.cs`, `Controls/SearchHighlight.cs`.

**Do:** all row parts; hover buttons; tick, strike, enter and leave animations; steps; headings; highlight; the leave animation for `row_leave`.

**Traps**
- The row stays in the message until you send `leave_done`; send it when the animation ends, exactly once, also when the row is scrolled away or the panel closes.
- `play_enter` is true in one message only. Start the animation then and do not restart it with the next message.
- Rows are known by id. A row whose id is still there keeps its widget, its hover state and its running animation.
- Wrapped titles use a strike through each line, one-line titles the moving line.
- Hover buttons are also visible while the row has keyboard focus.
- A ticked row that lingers can be unticked with a click.
- With reduced motion the brain sends no `row_leave`.
- Highlight ranges are UTF-16 (plan, section 7.1).

**Done when:** pictures `panel`, plus compact rows, search "report", Today with headings; adapted scripts `steps`, `today_search` pass.

### R4.4 ★ Edit form

**Open:** `EditPanel` in `Views/TaskRow.xaml`, `TaskRow.xaml.cs`, `Controls/MiniCalendar.*`.

**Traps:** only one form is open at a time. Enter in the title saves, in a step adds the next step, in the notes makes a line. Esc closes the calendar first, then the form. Each field sends its text at each change (`edit_text`); errors come back in the message. Do not check anything in Rust.

**Done when:** pictures `edit` and `calendar` Dark and Light; adapted script `repeat` passes.

### R4.5 Bars, footer, search box

**Open:** `PanelView.xaml` lines 290 to 310 and 400 to 527.

**Traps:** several bars can be visible at once, in the order of the XAML. The footer line and the filter marker slide only when the value changed. Search hides the list switcher and quick add.

**Done when:** pictures with undo bar, notice, reminder bar, empty list and search without a result; compared.

### R4.6 Cards

**Open:** `PanelView.xaml` from "Cards over the panel".

**Traps:** the brain says which card is open; a card takes the keyboard; Tab stays inside; Ctrl shortcuts are off. The panel under it does not react. Closing gives focus back to where it was.

**Done when:** pictures `newlist`, `deletelist`, clear completed, This week; adapted scripts `listswitcher`, `week` pass.

### R4.7 ★ Drag and drop

**Open:** `Views/PanelView.Drag.cs`, `Controls/DragLift.cs`, the mouse part of `TaskRow.xaml.cs`; `docs/TESTING.md` rows about dragging.

**Do:** own drag with `SetCapture`. The floating copy is drawn from the row's own drawing, inside the panel window.

**Traps**
- Starts after 6 pixels, not on buttons, boxes or an open form.
- Rows move only inside their priority group (question `group_ids`); elsewhere the "no" pointer shows and nothing changes.
- `WM_CAPTURECHANGED`, Esc, closing the panel or a `panel` message with other rows during the drag all cancel cleanly.
- Reminders keep working during a drag.
- The list scrolls when the pointer is near its edge, also while the mouse is still.
- The floating copy may be cut at the window's edge; C# showed it in its own window. If it looks different, use a pop-up window that lets clicks through.

**Done when:** tests for slots, groups and cancelling; `chipdrag` and `rowdrag` after the owner's OK.

### R4.8 Keys and names

**Open:** `HandlePanelKey` in `Views/IslandWindow.xaml.cs`, `OnPreviewKeyDown` in `TaskRow.xaml.cs`, all `AutomationProperties.Name` in both XAML files.

**Do:** `rust/tools/names-check.ps1`: opens each state in both programs, lists all UI Automation names with their type and compares the lists.

**Traps:** Esc closes one thing at a time, in the order of `HandlePanelKey`, and only when the setting allows it.

**Done when:** `names-check.ps1` shows no missing name for panel, edit form, cards and menus; keyboard-only use is described in `PROGRESS.md` (add, tick, edit, reorder, delete, undo).

### Midway check: STOP

Write `docs/rust/MIDWAY.md` with the same content as a gate report, commit, set `waiting-for-owner`, and stop. Until now the panel is tested with `--demo panel`; opening it by mouse comes next.

---

## Phase 5. The living island

`Views/IslandWindow.xaml.cs` has 1,457 lines. Read it in four parts and rebuild it in four files: `window.rs` (state, visibility, place), `alert.rs`, `place_drag.rs`, `focus_pill.rs`. The services behind it are in the brain already.

### R5.1 Reactions

**Open:** `OnReactionStarted` to `OnLifeTick` in the window; `Mascot/` as needed.

**Traps:** the brain decides which face and for how long; Rust only shows it. Suppression is a set of reasons: send each on and off separately. While hidden, nothing moves and no frame is drawn.

**Done when:** pictures with `--pop-seconds`; a scenario logs the same order of faces in both apps for add, tick, delete, last task done.

### R5.2 Mouse

**Open:** `OnHostMouseEnter`, `OnHostMouseLeave`, `OnHostClick`, `StartPeek`, `RefreshTuck`, `SlideTo`, `StartAutoCollapse`.

**Traps**
- `TrackMouseEvent` must be asked again after each leave.
- When the shape shrinks under a still mouse, Windows sends no message; check the pointer when a move ends.
- Hover never takes the focus from another program.
- Tuck, peek and auto-collapse stop while a reminder shows.

**Done when:** state tests for enter, leave, click in each state; pictures `info`, `peek`.

### R5.3 ★ Open and close

**Open:** `Expand`, `Collapse`, `EnsurePanel`, `OnPanelSizeChanged`, `Toggle`, `ToggleFromTray`, `OnClosing`, `ApplyVisibility`.

**Do:** keep the C# order exactly: end the alert, tell the brain `panel_opened`, grow the window, allow activation, bring to front, measure, animate, focus the add box. On close: `cancel_transient_ui`, `end_search`, animate, then shrink, then forbid activation.

**Traps**
- Growing and drawing happen in one `place`, or the island jumps when it opens upwards.
- Reopening during the close animation must work; the old "finished" step must not shrink the window.
- Prepare text layouts before the first opening, a moment after start (the first drawing with new text took 14 to 22 ms in the test).
- Closing by a click outside and a tray click arrive together; the 500 ms guard is in `ToggleFromTray`.
- Alt+F4 closes the panel only.

**Done when:** `--demo cycle:50 --full-motion`: at least 55 frames a second while moving, memory growth under 3 MB; a script opens and closes 20 times quickly at random moments and the window ends in the right size.

### R5.4 ★ Reminder pill

**Open:** `ShowReminderAlert` to `PulseReminder`, `RunAlertActionAsync`.

**Traps:** the answer to `ask alert` is given at once; the pill opens afterwards. The window becomes wider first and narrower only after the pill has shrunk. A second reminder waits while the mouse is on the first, otherwise it replaces it. When the panel opens, waiting reminders go to the bar (`alert_handed_over`). The border blinks slowly and is steady with reduced motion. Buttons keep the C# names ("Snooze 10 minutes").

**Done when:** tests for one or two rows of buttons, queue and hand-over; adapted scripts `snooze`, `p5a`, `p5c`, `p5f` pass.

### R5.5 Focus pill

**Open:** the focus parts of the window, `ViewModels/IslandViewModel.Focus.cs`.

**Traps:** minutes come from the brain, which wakes only when the number changes. Pause, resume and stop are commands. With and without mascot have different widths.

**Done when:** pictures of the focus pill in both widths; adapted script `focus` passes.

### R5.6 ★ Drag to place

**Open:** `OnPlacePress` to `Hop`; `docs/DRAG-PLACE-PLAN.md`.

**Traps:** a press without movement is still a click. Lost capture puts the island back. Where it snaps is the question `snap`; no arithmetic in Rust. The saved place belongs to the resting size.

**Done when:** state tests; `dragplace` after the owner's OK.

### R5.7 Quiet at rest

**Open:** `Services/EfficiencyMode.cs`; `docs/PLAN.md` section 6.7.

**Do:** in test builds write a log line each time a frame is drawn, `ti_pump` runs, or a repeating timer starts or stops. Efficiency mode is a command to the brain.

**Done when:** in 60 s closed, companion Off, no frame is drawn, no repeating timer runs, and `ti_pump` runs only for planned one-shots.

---

## Phase 6. Windows

### R6.1 ★ Exit and shutdown

**Open:** `ExitApp`, `OnExit`, session ending in `App.xaml.cs`.

**Do:** the export `ti_shutdown()`: save open settings, stop timers, end the pipe, close the database, release the lock. After it no other export is called.

**Traps:** order: hide the tray icon, close windows, `ti_shutdown`, end the loop. Windows shutting down (`WM_QUERYENDSESSION`, `WM_ENDSESSION`) saves and ends quickly. A C# worker thread may still call `wake` after the window is gone; that must be harmless. Do not unload the DLL.

**Done when:** adapted `p4a` passes; Exit leaves no process and no tray icon; 20 starts and exits in a row leave no crash entry in the Windows event log.

### R6.2 Tray

**Open:** `Services/TrayIconService.cs`, `TrayIconArt.cs`; copied `tray.rs`.

**Traps:** the message loop passes **every** message on. Free old icons (`DestroyIcon`). The text is at most 127 characters. A double-click must not toggle twice. Add the icon again when the event `tray` says so.

**Done when:** the icon pictures (light, dark, paused, 100 and 200 %) were compared; menu, click and notification pass in adapted `p4b`.

### R6.3 Start errors, hotkey, start with Windows

**Open:** `Services/StartupFailureDialog.cs`.

**Traps:** the error dialog must work when the brain could not start and when the DLL is missing. The hotkey is registered by the brain on the island's window; Rust only forwards `WM_HOTKEY`.

**Done when:** adapted `p4a`, `p4c`, `p4f` pass; a renamed DLL gives a clear message; the owner's own Run value is unchanged (compare before and after).

### R6.4 ★ Messages for recovery and full screen

**Open:** `Services/RecoveryCoordinator.cs`, `src/TaskIsland.Windows/PowerEventsService.cs`, `FullScreenDetector.cs`, `OnMessage` in `Compat.cs`.

**Do:** `WTSRegisterSessionNotification` for the island's window; forward `WM_HOTKEY`, `WM_POWERBROADCAST`, `WM_DISPLAYCHANGE`, `WM_DPICHANGED`, `WM_TIMECHANGE`, `WM_SETTINGCHANGE`, `WM_WTSSESSION_CHANGE` and the registered `TaskbarCreated`; for the notice window every message. Carry out the `window` events.

**Traps:** forward first, then do the own handling; for `WM_DPICHANGED` the other way round, as the comment in `OnPower` explains. Broadcasts reach only normal windows (plan, section 7.3). A monitor that is missing for some seconds after waking must not change the saved place.

**Done when:** adapted `p4b` passes. `p4d`, `p4e`, sleep and the second monitor are `needs-owner-check` with instructions.

---

## Phase 7. Settings (`ti-app::settings`)

### R7.1 Window and controls

**Open:** `Views/SettingsWindow.xaml` (first 60 lines), `SettingsWindow.xaml.cs`, `Themes/SettingsControls.xaml`, `Controls/SettingsControls.cs`, `Services/SettingsLauncher.cs`.

**Do:** `FramedWindow` 640 × 580 (smallest 560 × 460), navigation, card, row, `ToggleSwitch`, `SettingsSegment`, `SettingsSlider`, `SettingsCombo`, shortcut box.

**Traps:** a second "Settings…" brings the window to the front. Resizing draws without flicker. The title bar follows Dark and Light. Closing frees the window; the island never closes because of it.

**Done when:** picture of General, Dark and Light, compared.

### R7.2 General, Appearance, Behaviour

**Open:** `SettingsWindow.xaml` for these pages.

**Traps:** every change is sent at once; the brain saves (sliders after 300 ms). A shortcut that cannot be registered keeps the old one and says so. Rows that depend on others are greyed out as in the XAML. The `settings` event changes the island at once.

**Done when:** a table in `PROGRESS.md` lists every row with "acts at once" and "still there after a restart", both checked by the adapted `p5b`; three pictures compared.

### R7.3 Lists page and dialogs

**Open:** `SettingsWindow.xaml` (Lists), `Views/DialogWindow.cs`.

**Do:** the dialogs behind `ask`: confirm, info, choose, edit list (checks the name with `list_name` while typing), delete list, open and save file.

**Traps:** a dialog blocks its owner window but not reminders, tray or timers, so its loop handles all messages. Esc and ✕ mean "no". The dangerous button never has the first focus. If the program ends while a dialog is open, `ask` still returns an answer ("no").

**Done when:** picture of the page and of each dialog; the list part of `p5b` passes; a reminder appears while a dialog is open.

### R7.4 ★ Data page

**Open:** `SettingsWindow.xaml` (Data), `ViewModels/SettingsViewModel.Data.cs`.

**Traps:** the logic is done and tested; the danger is in the answers. A wrong button index or a "yes" for a closed dialog would reset or replace data. Check for each question what Esc, ✕, Cancel and each button send back. The save dialog starts in Downloads. While `busy`, buttons are off.

**Done when:** adapted `backupui`, `p6a` and `p6b` pass; a test presses Esc, ✕ and Cancel in every dialog of this page and the data stays the same; a folder that cannot be written shows the message word for word.

### R7.5 About and update check

**Open:** `SettingsWindow.xaml` (About), `ViewModels/SettingsViewModel.Update.cs`.

**Traps:** only `https://github.com/…` pages of this repository are opened. The version shown is the program's.

**Done when:** adapted `update` passes against the local test server; closing Settings brings memory back to within 3 MB.

---

## Phase 8. Finish

- **R8.1** Run all adapted scripts one after the other, all pictures, all scenarios, `names-check.ps1`, the comparison of R1.7. **Done when:** a table in `GATE-B.md` shows each with its result. Ask the owner before the mouse scripts.
- **R8.2** `rust/THIRD-PARTY-NOTICES.txt` from `cargo tree --prefix none -e normal`, the NuGet packages, the .NET runtime (it is inside the DLL) and SQLite, each with its licence. **Done when:** everything in the program is listed.
- **R8.3** `rust/installer/TaskIsland-Rust.iss` from `installer/TaskIsland.iss`. Three files: program, brain, SQLite. Another AppId, name and folder (plan, section 5.2). No start-with-Windows entry, no `taskkill`. Build it into `rust\target\installer\`; **do not run it**. **Done when:** it compiles, and a search for the C# AppId and folder finds nothing.
- **R8.4** Fill the table of the plan's section 1. C# Release and Rust Release (`dev-tools`) with the same seeded data and options; idle CPU for five minutes, both at the same time. **Done when:** three runs each for start time and memory, median written down, misses said clearly.
- **R8.5** Give every line of the plan's section 9 a status. **Done when:** no line is empty.

### Gate B: STOP

Write `docs/rust/GATE-B.md`: results, measurements, parity list, deviations, blocked steps, known bugs, and each `needs-owner-check` with what to do and what should happen. Commit and stop.
