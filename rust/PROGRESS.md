# Rebuild with Rust and C#: progress

Branch `rust-rebuild` (local, not pushed) · Plan: `docs/PLAN-RUST-REBUILD.md` · Steps: `docs/RUST-BUILD.md`

**Next: the nine Gate B findings are fixed (2026-12-24, `docs/rust/GATE-B.md`, "After the review"). Growth after 200 openings now 1.6 MB (target 3). `edit-check` and `keys-check` pass on the screen (2026-12-25). Left: the owner's hand checks.**

Status values: `todo` · `in-progress` · `done` · `needs-owner-check` · `blocked` · `waiting-for-owner`

## Handover

(At most ten lines for the next session. Replace the old text each time.)

Sessions 1 to 16 done. Wait for the Gate B review; do not push, merge or tag. Start with "Known misses" in the report.
- `with_app` in `ti-app/src/app.rs`: inside it use `send`, `send_text` or `then`; they run when nothing is borrowed any
  more. Call `self.bridge` directly only for `query` and `events`. A dialog runs its own message loop, so nothing may be
  borrowed while the brain works. Check with `tools/dialog-check.ps1`.
- `ti-app` has `forbid(unsafe_code)`: calls into Windows go into `ti-win` (`desktop.rs`, `message_window.rs`).
- A picture is only drawn when something visible changed: a new animated part must report it (`take_changed`).
- Dialogs are in `ti-app/src/dialogs.rs`. Never repaint in a loop: it starves the timers.

## Status

| Session | Step | What | Status | Notes (tests, what you saw) |
|---|---|---|---|---|
| 1 | R0.1 | Both halves build together | done | `check.ps1 -Full` green (719 + 243 C# tests); exe shows RieSources, TaskIsland 2.0.0 |
| 1 | R0.2 | Reference pictures | done | 42 C# pictures in `rust/shots/` (135 s); opened panel, edit, lists settings: made-up tasks show |
| 1 | R0.3 | Copy the GlassFolders code | done | `check.ps1 -Full` green; 59 Rust tests ran and passed; no `gf_` or `GlassFolders` left in `rust/crates` |
| 2 | R1.1 | ★ The connection | done | scenarios `basics` (14 checks, as the example) and `robustness` (9) pass, among them 1,000 wakes from another thread |
| 2 | R1.2 | ★ Start as the app does | done | first start, second start (2 + `open`), 1.1.0 upgrade with safety copy, damaged file restore and exit; log matches the C# log except two window lines (`compare-logs.ps1`); real Run value unchanged |
| 2 | R1.3 | ★ The panel message | done | the whole panel in one message; `check-bindings.py` 142 bindings, 0 missing; scenario `panel`; 500 rows 0.8 ms (brain built Release, Rust side Debug) |
| 3 | R1.4 | ★ Commands and questions | done | 74 commands, 4 questions; `check-commands.py` 89 C# actions all mapped, every command used by a scenario; `panel`, `lists` |
| 3 | R1.5 | The island's messages | done | scenario `island`: random pop and its end, reminder pill asked and "Done" works, 3 s focus finishes, pause; lock/unlock in `basics`. Sleepy face not tested (60-minute timer, no test switch) |
| 3 | R1.6 | Settings and dialogs | done | scenario `settings`: every row changed, found again after a restart (`_settings_again`), list buttons, 50 openings +2 KB; `data`: export, import merge and replace, backup, restore, clear, delete backups, reset. "Check for updates" not called (it asks GitHub) |
| 3 | R1.7 | ★ The native build gives the same answers | done | `tools\parity\run.ps1`: 386 answers from normal .NET and from the DLL, 0 different; `git diff bf51c5a -- src` empty; `check.ps1 -Full` green (719 + 243 C# tests) |
| 4 | R2.1 | Colours and fonts | done | `ti_ui::theme::Theme` dark/light/with_accent; tests read `Dark.xaml`, `Light.xaml` and the mascot colours of `Controls.xaml` and compare every one; fonts by the C# lists |
| 4 | R2.2 | Animation | done | `ti_ui::anim::Animator`: values from the time passed, the app's two curves solved as in `FluentEase.cs`; tests for curves, take-over, late frame, key frames, zero and brain-given durations, repeating |
| 4 | R2.3 | ★ Window host | done | `LayeredWindow::place` (one call), `FramedWindow`, redraw after a lost device; test on a hidden desktop: 200 `place` calls, rectangle and bitmap right, GDI handles level. No earlier hidden-desktop helper existed, so the test has its own |
| 5 | R2.4 | ★ Island shape | done | `ti_app::island::host::IslandHost` (+ shadow): tests compare the end of every state and edge and three points of a move with numbers worked out from `IslandHost.cs`; pictures with R2.7 |
| 5 | R2.5 | Face | done | `island::face::FaceRig` + `expressions` (path strings copied); tests draw all 12 faces, both Mini versions and the middle of a change; comparison with R2.7. Geometry is now made once per path (one Direct2D factory per thread) |
| 5 | R2.6 | Position and styles | done | `island::place` (styles, the brain's answer); `tools\compare-place.ps1`: top middle, left edge, bottom edge and free give the same log line as the C# app. The brain's `place` answer gained `bottom_anchored` and `compact_centre` |
| 5 | R2.7 | Start, log, pictures | done | 18 pictures (mini, info, sleepy, no-mascot, 12 faces) within 3/255 away from edges (tools/flat-diff.py, worst 3); normal run, second start, missing-DLL box checked. Found and fixed: a crash at process exit (shared D2D factory released too late) |
| 5 | R2.8 | Screen-reader base | done | ti_ui::access (AccessKit); tools/uia-check.ps1: window and island found by name, pressing it opens the panel |
| 5 | **Gate A** | Report, then stop | done | Reviewed 2026-12-24, findings fixed. `docs/rust/GATE-A.md`; click-through, frames, 50 openings pass; CPU at rest and growth after 200 openings over target. Owner said to carry on to session 10 |
| 6 | R3.1 | Buttons and chips | done | controls/button.rs: Button (17 styles), RoundCheck, PriorityChip, draw_ring, Clicked; per-style size/colour tests |
| 6 | R3.2 | Keyboard focus | done | Tab order with wrap, arrows in radio groups, Show wrapper for hidden widgets, focus moves to a neighbour, ring after keys only; 5 tests |
| 6 | R3.3 | Text box | done | new edit.rs (rules) + TextBox (QuickAdd, Field); 7 tests with aé👨‍👩‍👧买; the right-click menu pop-up itself comes with R3.7; IME uses the Windows composition window: needs-owner-check |
| 6 | R3.4 | Notes box | done | TextBox::area(): wrap, column-keeping Up/Down, Home/End per seen line, 52 to 96 then scroll, CRLF stored; 5 tests |
| 7 | R3.5 | Scrolling | done | widget/scroll.rs: ScrollView with the thin overlay bar (10 px gutter), ScrollRow for the chips; 4 tests |
| 7 | R3.6 | ★ Row list | done | widget/list.rs VirtualList<K, S: RowSource<K>> (K also needs Hash); 7 tests with 500 rows: under 30 rows alive, anchor kept, focus and pinned row kept |
| 7 | R3.7 | ★ Pop-ups | done | ti-ui/src/popup: menu, calendar, tooltip and drop-down window on the normal message loop (the copied menu.rs/tooltip.rs with their own loop are removed; no submenus, TaskIsland has none); tests for placement, numbers, keys, leap February, one real window. A real outside click and Alt+Tab not tried yet (gallery / R4: the owner window closes pop-ups when deactivated) |
| 7 | R3.8 | Gallery | done | --demo gallery, both themes; compared with C# panel, edit and settings pictures; differences in docs/rust/GALLERY.md |
| 8 | R4.1 | Frame, header, lists | done | ti-app/src/panel (root, switcher, acts) in the island; pictures panel dark/light/drop-down/no-mascot match C# above the quick-add line. Menus, drop-down and clicks not yet tried by hand; Settings entry only logs (phase 7) |
| 8 | R4.2 | Quick add | done | panel/quick.rs; screen reader actions on the panel and pop-ups; tools/quickadd-check.ps1 passes (adds by names only, saved once with a due time); typed-date picture looked at. Shake, right-click menus and the list tag menu not tried by hand |
| 8 | R4.3 | ★ Task rows | partly | panel/rows.rs; tools/rows-check.ps1 passes (Today, heading, steps, tick, delete); pictures panel/compact/Today match. Fixed: layout containers hid their contents from screen readers. Still open: full steps + today_search scripts and the search picture (need R4.4/R4.5); animations and hover not watched by eye |
| 9 | R4.4 | ★ Edit form | partly | panel/form.rs, date pop-up, box menus, Alt+Up/Down; tools/edit-check.ps1 passes; pictures edit dark/light match; old repeat script passes all. Calendar pop-up not looked at (old --snap does not capture pop-ups); box right-click menu not tried |
| 9 | R4.5 | Bars, footer, search box | partly | panel/bottom.rs: bars, footer, filter, search box; row/bar/date texts announced to screen readers. tools/bars-shots.ps1 pictures (undo bar, search without result) match; old-ui-test.ps1 steps passes all. Notice bar and empty list not photographed; bar slide-in not watched |
| 9 | R4.6 | Cards | partly | panel/cards.rs (list editor, delete list, clear completed, This week), list menus with "..." in the drop-down. old week script passes all; listswitcher passes all but Ctrl+1/Ctrl+0 (R4.8) with the list style set in the database (no Settings window yet). Pictures newlist, clear completed, This week match; delete list card not comparable (old demo does not open it) |
| 10 | R4.7 | ★ Drag and drop | partly | panel/drag.rs + drag_view.rs. 7 unit tests; tools/drag-check.ps1 drags rows and chips in the running app by posted mouse messages (real mouse not moved) and passes; mid-drag pictures looked at. chipdrag/rowdrag NOT run (they move the real mouse and need the owner OK). The copy is drawn inside the panel (cut at its edge; no separate pop-up), appears without the pull-out bounce and vanishes without fading; scrolling near the list end not tried with a long list |
| 10 | R4.8 | Keys and names | partly | panel/keys.rs. tools/names-check.ps1: no missing name for panel, steps, menus, clear-completed, This week; 23 differences left (see MIDWAY.md). Keyboard only, checked by tools/keys-check.ps1: add = type in the box, Enter; tick = Tab to the task, Space; edit = F2, type, Enter; reorder = Alt+Up / Alt+Down; delete = Delete; undo = Tab to Undo, Space. Ctrl+F search, Ctrl+D Today, Ctrl+0..9 and Ctrl+Tab lists, Esc closes one thing at a time |
| 10 | **Midway check** | Report, then stop | done | Reviewed 2026-12-24, findings fixed. `docs/rust/MIDWAY.md`, "After the review" |
| 11 | R5.1 | Reactions | done | app/window.rs: react, hidden window draws nothing. Which face and how long is the brain (the app's own C#); the order of faces was not compared with the C# app by a script |
| 11 | R5.2 | Mouse | done | app/rules.rs: enter, leave, click, sliver as plain decisions, 5 tests; pictures info, peek match. Real hover and the sliver not watched by eye |
| 11 | R5.3 | ★ Open and close | partly | ★ re-read. tools/quickopen-check.ps1: 40 quick rounds end at the right size, WM_CLOSE closes the panel only. Frames a second while moving still under 55 at worst (see MIDWAY.md). Toggle-from-tray comes with R6.2 |
| 11 | R5.4 | ★ Reminder pill | partly | ★ re-read. app/alert.rs + island/alert.rs (3 tests). Old scripts snooze and p5f pass; p5a passes all but the tray balloon (R6.2); p5c needs tray and Settings (R6.2, R7). The queue behind a pill under the mouse has no test of its own. Each pill has its own number, so a button always acts on the pill that is shown |
| 12 | R5.5 | Focus pill | partly | island/focus.rs + app/focus.rs (2 tests, rules test, scenario). Pictures focus rest, hover, no-mascot match C#. tools/focus-check.ps1 (16 checks, no real mouse) passes; the old focus script is not run: it moves the real mouse and needs TaskIsland in front (owner OK), and tray and Settings. Reminders found at start now get the pill too |
| 12 | R5.6 | ★ Drag to place | partly | ★ re-read. app/drag.rs. tools/place-check.ps1 (9 checks, posted messages): move, cancel, saved after restart, small press is a click. The old dragplace script is not run: it moves the real mouse (owner OK) |
| 12 | R5.7 | Quiet at rest | done | tools/quiet-check.ps1 on a hidden screen: in 60 s closed with Companion off, 0 pictures, 0 repeating timers, 0 wakes of the brain. Trace lines only with TASKISLAND_TRACE set (not every test run). Efficiency mode is the app's own class in the brain |
| 13 | R6.1 | ★ Exit and shutdown | done | ★ re-read. `ti_shutdown`; WM_ENDSESSION saves and ends. exit-check: 20 starts and ends in a row, 0 crash entries. Adapted p4a: 20 pass, 3 cannot pass on the hidden screen (no tray, no foreground) |
| 13 | R6.2 | Tray | needs-owner-check | tray-check 23 of 23; adapted p4b 38 of 39 (see Deviations). Icon beside the C# drawing: the same. The real tray icon and its notification have not been seen: the hidden screen has no taskbar |
| 13 | R6.3 | Start errors, hotkey, start with Windows | done | Adapted p4c all pass (without "Open data folder"), p4f all pass (Alt+F4 skipped), start-check 11 of 11 with the DLL missing. The real Run value was unchanged (p4a) |
| 13 | R6.4 | ★ Messages for recovery and full screen | needs-owner-check | ★ re-read. Messages, lock and unlock, TaskbarCreated: tray-check and p4b. Sleep, second monitor, full screen, p4d and p4e: see below |
| 14 | R7.1 | Window and controls | done | General Dark and Light compared with C#: same layout and colours; the C# button labels and card edges match. No Mica (see Deviations) |
| 14 | R7.2 | General, Appearance, Behaviour | done | `tools/settings-check.ps1` on the hidden screen: 78 ok, 0 failed (table below). Pictures of Appearance, Behaviour, About compared |
| 14 | R7.3 | Lists page and dialogs | done | `tools/settings-dialogs-check.ps1` on the hidden screen: 27 ok, 0 failed (new, rename, delete empty, delete with move; Esc, ✕, Cancel change nothing; a reminder fires while a dialog is open). Dialog pictures looked at (`shots/dialogs`); the C# has no picture mode for dialogs, so none side by side. The save and open file dialogs are tested with R7.4 |
| 15 | R7.4 | ★ Data page | done | ★ re-read. `tools/settings-data-check.ps1` on the hidden screen: 63 ok, 0 failed (Esc, ✕, Cancel in every question and closed file pickers change nothing; export, back up, merge, restore, clear and Undo work; a file that cannot be written shows the message; the save picker starts in Downloads). Old `backupui`, `p6a`, `p6b` through `old-ui-test.ps1`: 0 failures (debug build) |
| 15 | R7.5 | About, update check | partly | `update` through `old-ui-test.ps1` on the hidden screen: all passed (local test server, and one request to the real GitHub). The version shown is the program's. Links: the unchanged C# allows only the releases page of this repository for an update, and rie-sources.com plus the GitHub page on About; no button that opens a browser was pressed. Memory (`tools/settings-memory-check.ps1`): **target of 3 MB missed** with all six pages, +3.6 to +5.8 MB after the first closing (+1.8 to +2.6 MB with General only); no steady growth over 15 openings. An aggressive clean-up on closing brought it down from +6.2 to +3.9 MB in the General-only case |
| 16 | R8.1 | All scripts, pictures and scenarios again | done | see `docs/rust/GATE-B.md`: unseen and on the screen; what is left different is listed there. Scripts that move the real mouse were not run |
| 16 | R8.2 | Third-party notices | done | `THIRD-PARTY-NOTICES.txt` |
| 16 | R8.3 | Preview installer (build only) | done | compiles, 6.0 MB; not run; no C# AppId or folder in it |
| 16 | R8.4 | Measurements | done | `tools/measure.ps1`, table in `docs/rust/GATE-B.md`. All targets met except growth after 200 openings: +11.7 MB, target 3 |
| 16 | R8.5 | Parity list | done | in `docs/rust/GATE-B.md`; no line is missing |
| 16 | **Gate B** | Report, then stop | done | Reviewed 2026-12-24: nine findings, all fixed the same day |

## Deviations from the guide or from C#

(step, what, why)

- R6: adapted p4b, "one recovery for resume + display change": a posted WM_DISPLAYCHANGE reaches the brain both as the
  window's message and as "display settings changed", so the log line names three reasons, not two. A real change does
  that in C# too.
- R6: the island is the window in front when a full-screen check finds nothing: "full screen ended" is then ignored, as
  `FullScreenDetector.IsOwn` does in C#.
- R6.1-R6.2 and R6.3-R6.4 are one commit each. R7.1-R7.2 too.
- R7.1: the Settings window has no Mica backdrop. It uses the solid colour the C# falls back to when Mica is not there.
- R7.3: the list editor says what is wrong with a name while it is typed, as the guide asks; the C# says it only when
  Create or Save is pressed (which also works here).
- R7.3: the name field of the list editor has no right-click menu (WPF's text box has one). Ctrl+C, V, X, A work.
- R7.3: found and fixed while testing: a dialog that repainted all the time kept timers from firing; an error was logged
  when the program ended with a dialog open (`brain/Exports.cs`).
- R7.1: the drop-downs are popup menus (`MenuList`), not a combo box widget. To assistive tools they are still combo boxes.
- Review: Windows' light/dark setting and accent colour are followed while the program runs, as the C# app does. No step
  of the guide mentions it; built with the review fixes (`App.WindowsPreferenceChanged` in `brain/Compat.cs`).
- Review: near the end of the list or the chip row a drag scrolls 600 and 400 DIPs a second. C# moves 12 and 8 each time
  Windows reports the pointer, so its speed depends on the mouse; the ratio is kept.
- Review: Esc and a removed row: C# loses the keyboard when the focused row goes; here the next one gets it, so Esc still
  empties the add box first.
- R1.6: About-page links and the update page are opened by the linked C# code itself (`Process.Start`), as in the app. No test calls it with a real link.
- R1.5: "a reminder for a task due in 2 s" is tested with a task due in the current minute: due times have no seconds.
- R1.3 and R1.4 are one commit: the panel scenarios of R1.3 need the commands of R1.4.
- R1.4: the robustness case "exception in a command" now sends `select_chip` without a digit, because an unknown row id is now ignored with a log line, as R1.4 asks.
- R1.2: the lines "island placed on …" and "tray icon shown" are written by the island window and tray in C#, so the Rust side writes them in R2 and R6. The settings logic is now made only when first used.
- R1.1: each scenario runs in its own process (`examples/scenarios/`), because a native DLL cannot be unloaded; this also gives real restart checks.
- R0.3: the message box sits on a new plain card window (`ti-ui/src/dialogs/card_window.rs`) because the frosted-glass window is not copied. It has no shadow and cannot be dragged; R7 gives it TaskIsland's look.
- R0.3: not copied or removed, because they only fit GlassFolders: wallpaper label styles, folder glyphs, file-picker presets, the animation settings service; and the tests that used these or read GlassFolders' XAML files (theme colours, icon shapes).
- R0.3: helper calls came from GlassFolders `desktop.rs` and `capture.rs` into `ti-win/src/monitors.rs` and `system.rs`.

## Blocked

(step, what was tried, error text)

## Needs owner check

(what to do, what should happen)

To try, when you have the test build open (not the installed TaskIsland):
- R6.2: look at the tray icon (light and dark taskbar), right-click it, and let a reminder fall due: a Windows
  notification should appear, and a click on it should open that list.
- R6.4: put the PC to sleep and wake it: the island should be in its place and the reminders still on time.
- R6.4: with a second monitor, choose it, unplug and plug it back: the island moves and returns, the choice is kept.
- R6.4: with "hide in full screen" on, play a full-screen video: the island goes, and comes back afterwards.
- Old scripts p4d and p4e (real mouse, full screen): only with your OK while the PC is free.

## R7.2: each row of Settings

`tools/settings-check.ps1` changes each row through UI Automation, reads the database, restarts and reads the window again.

| Page | Rows | Acts at once | Still there after a restart |
|---|---|---|---|
| General | Start with Windows; Open expanded; Collapse on click outside; Collapse with Esc; Always show the notch | yes (5/5) | yes (5/5) |
| Appearance | Theme; Accent; Row size; Lists at the top; Notch width; Horizontal; Vertical; Opacity; Mascot; Face pops up; Companion; Animations; Follow Windows | yes (13/13) | yes (13/13) |
| Behaviour | Display; Full screen; Collapse by itself; After sleep; Hover; Slide out; Focus length; Weekly note; Remind before; Widen on reminder; Reminder width; Red border; Reminders | yes (13/13) | yes (13/13) |
| Lists | Default list; The notch counts | yes (2/2) | yes (2/2) |

Not tested: the shortcut box (needs real key presses; R8.1), resizing without flicker and a second "Settings…" from the
tray bringing the window to the front (need the visible screen).

## Ideas for later

(not built in this rebuild)

## Measurements

| Date | Step | Private MB | Working set MB | Idle CPU % of a core | Start ms | Installed MB |
|---|---|---|---|---|---|---|
| 2026-12-23 | bridge example, no drawing | 8.4 | 23 | | | 8.4 |
| 2026-12-23 | Gate A, Release, empty panel | 15.4 | 37 | 1.8 to 4.6 | 150 | 10.6 |
| 2026-12-24 | After the review (C# beside it: 0.55 to 0.64) | | | 0.64 to 0.73 | | |
| 2026-12-24 | After the review, `gate-a.ps1` | 13.9 | 35.8 | 0.83 | 238 | 11.1 |

## Release 2.0.0 (2026-12-25)

The owner asked for the release. `tools/release.ps1` builds it with `final-identity` (installer `installer/TaskIsland.iss`,
same AppId as 1.2.1; `installer/old-files.iss` deletes the 260 old files). `tools/upgrade-test.ps1` passed on test
builds of both installers with made-up data: 265 files before, 7 after, tasks, Start menu entry and Start with Windows
unchanged. Not tested: the real installers over the owner's real install and data. Published as a pre-release.
Going back with the 1.2.1 setup over 2.0.0 works but leaves `TaskIsland.Brain.dll` and the notices until uninstall.
