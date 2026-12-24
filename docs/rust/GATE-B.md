# Gate B report (session 16)

Branch `rust-rebuild`, local only. Scripts and measurements are finished; what only the owner can try is listed below.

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
| Old script p4a, on the screen | passed |
| Old script p4b | 1 line differs: one recovery names three reasons, not two (see PROGRESS "Deviations") |
| Old script p5c | 20 pass; 2 lines ("Surprised face shows") read a debug file that only the old screen code writes, so they cannot be read here |
| Old script p5d (prints memory only) | Settings closed: 22.0 to 22.5 MB, from 19.5 MB before |
| Old script listswitcher, on the screen | passed, 25 lines; it now uses the real Settings window |
| `edit-check`, `keys-check`; old steps, week, today_search, repeat, snooze, on the screen | passed |
| `names-check`, on the screen | 23 differences, the kinds explained in MIDWAY.md. One of four runs lost the foreground and skipped the edit form |
| `bars-shots`, on the screen | pictures looked at: same layout. The new program shows the blue keyboard outline on a button pressed through the screen-reader interface, the old one mostly does not. Heights differ in two pictures (clear completed, This week) because the undo bar was still showing in one program |
| Old mouse scripts focus, chipdrag, rowdrag, dragplace, p4d, p4e | not run: they move the real mouse. `focus-check`, `drag-check`, `place-check` cover the first four by posted messages |

`op.ps1` is a picture helper, not a test.

Pictures: mini, info, face, panel, edit, new-list and calendar pictures match apart from letter smoothing. The delete-list
picture cannot be compared (the C# test option picks the Today chip, so it opens nothing). Settings pictures differ in size
(the C# picture ignores screen scale), layout the same.

## Found and fixed in this session

- The release build of the C# half did not compile (a test-only line was not fenced). Only test builds had been used.
- The program needed `VCRUNTIME140.dll`, which a clean Windows may not have. It is now built in.
- The `calendar` test option was missing in the Rust program.
- Check scripts had setup faults: a reminder of a made-up task covered the island (rows, drag, names, bars, steps, week,
  today_search; it depends on the time of day), and a stand-in tray menu closed the program (p5c, p5d, listswitcher).
  Reminders are now off in those scripts' data. No expected value was changed.
- Building the Microsoft runtime in caused a linker warning; fixed.

## Licences (R8.2) and installer (R8.3)

`rust/THIRD-PARTY-NOTICES.txt`. `rust/installer/TaskIsland-Rust.iss` compiles to
`rust/target/installer/TaskIsland-Rust-Preview-Setup-2.0.0-x64.exe` (6.0 MB). **Not run.** Own AppId, name and folder; no
start-with-Windows entry; no forced closing. A search for the C# AppId and folder in it finds nothing.

## Measurements (R8.4)

| Measure | C# 1.2.1 | Target | Rust |
|---|---|---|---|
| Installed size, three files | 160 MB | under 15 MB | 11.4 MB |
| Installer | 53.5 MB | under 8 MB | 6.0 MB |
| Private memory at rest | 55.0 MB (55, 55, 54.8) | under 20 MB | 14.3 MB (14.8, 14.3, 13.9) |
| Private memory, panel open | 59.7 MB (three times) | under 35 MB | 33.5 MB (33.1, 33.5, 35.1), one run just over |
| Working set at rest | 120.9 MB | under 50 MB | 38.9 MB |
| Start to visible pill (not a cold start) | 1.21 s (1.21, 1.20, 1.21) | under 0.5 s | 0.23 s (0.23, 0.27, 0.13) |
| CPU at rest, both at once, 3 x 5 minutes, share of one core | 0.90 % (0.87, 1.16, 0.90) | not higher than C# | 0.70 % (0.70, 0.35, 0.75) |
| Private memory growth, 2 against 200 openings | not measured (no such switch) | under 3 MB | **11.7 MB (11.7, 10.7, 12.6), missed** |

Release builds, `tools/measure.ps1`, middle of three runs after a warm-up, same made-up data, reminders off. The
running program had the test options built in; the sizes are of the final build.

**Is the growth a leak?** One process, 350 openings on a hidden desktop, private memory: 40.3 MB after 30 s, 44.7 after
60 s, 48.1 after 120 s, then 46.7 to 50.3 MB until the end (highest reading 510 s), and 32.8 MB after the last opening.
Handles 465 to 480, slowly up. So it climbs, stays nearly level and gives the memory back. But the level is about 8 MB
higher than at midway (40 to 43 MB), and a small creep of 1 to 2 MB over the last six minutes cannot be ruled out.

**Frames a second** in the same run, 700 movements (hidden desktop, not the real screen): middle 68, highest 76, lowest 40;
4 of 700 under the 55 of the target.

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
| Tasks | priorities; repeat; tick, stay, next one | script |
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
| Quality | keyboard only; names for a screen reader | script |
| Quality | Narrator; Chinese typing; 100, 150, 200 % scale (only 125 % seen); reduced motion | needs-owner-check |
| Quality | targets of section 1 | script; all met but growth after 200 openings |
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
- Growth after 200 openings: +11.7 MB, target 3 MB (7.2 MB at midway). It levels off and comes back, see above; the cause
  of the higher level since midway was not looked for.
- Lowest frame rate 40, target 55 (4 of 700 movements). Not measured again on the real screen.
- Private memory with the panel open is close to its limit: 33.5 MB, one run 35.1, target 35.
- One Rust test moves the real mouse (runs with every `check.ps1`).
- The scenario "a bad shortcut says why" failed about 1 run in 5 before the review; its cause was fixed then.

## Deviations and blocked steps

Deviations: see `rust/PROGRESS.md`. Blocked steps: none.
