# Gate B report (session 16)

Branch `rust-rebuild`, local only. **Not finished:** the parts marked PENDING need the real screen.

## Results (R8.1)

Unseen = on a desktop that is never shown (`tools/hidden.ps1`): no tray, no foreground window, no real mouse or keys.

| Check | Result |
|---|---|
| `check.ps1 -Full` (C# tests, Rust tests, clippy, 12 scenarios) | ALL GREEN |
| `check.ps1 -Release` | ALL GREEN after two fixes (see "Found and fixed") |
| `compare.ps1` (49 pictures per program), `compare-place.ps1`, `compare-logs.ps1` | run; places 0 of 4 different; pictures looked at (see below) |
| settings, settings-dialogs, settings-data, tray, exit, start, focus, place, quiet, quickopen, dialog, drag, rows, quickadd, uia checks | all passed |
| `settings-memory-check` | 1 miss: see "Known misses" |
| Old scripts p4c, p4f, p5a, p5e, p5f, p6a, p6b, backupui, update | passed |
| Old script p4a | 3 lines need the real screen (tray icon, foreground, shortcut) |
| Old script p4b | 1 line differs: one recovery names three reasons, not two (see PROGRESS "Deviations") |
| Old script p5c | 20 pass; 2 lines ("Surprised face shows") read a debug file that only the old screen code writes, so they cannot be read here |
| Old script p5d (prints memory only) | Settings closed: 22.0 to 22.5 MB, from 19.5 MB before |
| Old script listswitcher | 4 lines need the real screen (Ctrl keys, Esc, chips) - PENDING |
| `names-check`, `edit-check`, `keys-check`, `bars-shots`; old steps, week, today_search, repeat, snooze | PENDING (they type keys or photograph the screen) |
| Old mouse scripts focus, chipdrag, rowdrag, dragplace, p4d, p4e | not run: they move the real mouse. `focus-check`, `drag-check`, `place-check` cover the first four by posted messages |

`op.ps1` is a picture helper, not a test.

Pictures: mini, info, face, panel, edit, new-list and calendar pictures match apart from letter smoothing. The delete-list
picture cannot be compared (the C# test option picks the Today chip, so it opens nothing). Settings pictures differ in size
(the C# picture ignores screen scale), layout the same.

## Found and fixed in this session

- The release build of the C# half did not compile (a test-only line was not fenced). Only test builds had been used.
- The program needed `VCRUNTIME140.dll`, which a clean Windows may not have. It is now built in.
- The `calendar` test option was missing in the Rust program.
- Three check scripts had setup faults (a reminder covering the island; a stand-in tray menu that closed the program).

## Licences (R8.2) and installer (R8.3)

`rust/THIRD-PARTY-NOTICES.txt`. `rust/installer/TaskIsland-Rust.iss` compiles to
`rust/target/installer/TaskIsland-Rust-Preview-Setup-2.0.0-x64.exe` (6.0 MB). **Not run.** Own AppId, name and folder; no
start-with-Windows entry; no forced closing. A search for the C# AppId and folder in it finds nothing.

## Measurements (R8.4)

| Measure | C# 1.2.1 | Target | Rust |
|---|---|---|---|
| Installed size, three files | 160 MB | under 15 MB | 11.9 MB |
| Installer | 53.5 MB | under 8 MB | 6.0 MB |
| Private memory at rest, panel open; working set; start time; CPU at rest; growth after 200 openings | PENDING | | PENDING (`tools/measure.ps1`) |

## Parity list (R8.5)

`script` = a script drives the running program; `test` = unit, scenario or C# test; `picture` = compared by eye;
`needs-owner-check` = not verified.

| Area | Item | Status |
|---|---|---|
| Data | opens C# data | script |
| Data | C# app opens the data again after Rust | needs-owner-check (same data code, schema unchanged, not run) |
| Data | upgrade from 1.1.0 with safety copy | test |
| Data | newer database refused | test |
| Data | backups, restore, broken file kept | script |
| Data | export and import 1 and 2 | test (format 2 also script) |
| Data | reset | script |
| Tasks | add; typed dates; lists; edit, notes, steps; delete and undo; reorder by mouse and keys; Today; clear completed | script |
| Tasks | priorities; repeat; tick, stay, next one | script (old repeat and steps: rerun PENDING) |
| Tasks | search with highlight | picture |
| Island | 12 faces; sleepy face | picture |
| Island | companion; 60-minute sleepy timer; hover; tuck; blinking border; reminder queue behind a hovered pill | needs-owner-check |
| Island | peek, click; focus pill; reminder pill with buttons; drag to place; opens upwards; click-through | script |
| Island | auto-collapse | test |
| Windows | hotkey (posted), start with Windows, single instance, Explorer restart, Alt+F4 | script |
| Windows | tray icon and notification; a real shortcut press; sleep; display or scale change; full-screen apps; second monitor; Efficiency mode | needs-owner-check (lock and tray messages: script) |
| Settings | every row on six pages; dialogs; update check and question; accent; opacity; row size | script |
| Settings | light, dark, follow Windows | test |
| Settings | shortcut box | needs-owner-check |
| Quality | keyboard only; names for a screen reader | script (rerun PENDING) |
| Quality | Narrator; Chinese typing; 100, 150, 200 % scale (only 125 % seen); reduced motion | needs-owner-check |
| Quality | targets of section 1 | PENDING |
| Quality | no warnings | test |

No line is `missing`.

## Needs owner check (what to do, what should happen)

Use the test build (`rust\target\release\TaskIslandRust.exe`); it keeps its own data, apart from your TaskIsland.

1. Tray icon: look at it on the taskbar and right-click it. It should look like the old one and show the same menu.
2. Let a task fall due: a Windows notification appears; a click opens that list.
3. Press the shortcut (Settings > Behaviour shows it); then change it in the shortcut box.
4. Sleep and wake the PC: the island is in place, reminders still on time.
5. Second monitor: choose it, unplug, plug back: the island moves and returns.
6. Full-screen video with "hide in full screen" on: the island hides and comes back.
7. Type Chinese into a task; turn on Narrator and move through the panel; try 100 % and 150 % scale.
8. Rest the mouse on the island, leave it to slide away, leave it alone for an hour (sleepy face).

## Known misses and risks

- Memory after closing Settings: +3.6 to +5.8 MB, target 3 MB. It does not keep growing over 15 openings.
- From the midway report: growth after 200 openings 7.2 MB (target under 3) and lowest frame rate 45 (target 55). To be
  measured again (PENDING).
- One Rust test moves the real mouse (runs with every `check.ps1`).
- The scenario "a bad shortcut says why" failed about 1 run in 5 before the review; its cause was fixed then.

## Deviations and blocked steps

Deviations: see `rust/PROGRESS.md`. Blocked steps: none.
