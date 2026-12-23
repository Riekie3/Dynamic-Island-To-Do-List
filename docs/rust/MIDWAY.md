# Midway check: the panel (sessions 6 to 10)

> **Reviewed by Opus on 2026-12-24; everything it found is fixed.** What changed and the new numbers are in "After the
> review" at the end. The text below is the report as it was before, with two wrong statements corrected.

Date 2026-12-24. Branch `rust-rebuild` (local, not pushed). Waiting for the owner and the Opus review. Gate A's review
(`GATE-A.md`) is also still open: a foundation problem found there could mean rework here.

## Short version

The open panel looks practically the same as version 1.2.1 and does its main jobs: add, tick, edit, delete and undo,
search, lists, cards, drag to reorder, keyboard and screen-reader use. You cannot yet open it by clicking the island
with the mouse, and there is no tray icon or Settings window; those come in sessions 11 to 15. Nobody has used it by
hand yet: everything below was checked by scripts and pictures.

## Checks

| Check | Result |
|---|---|
| C# tests | 962 passed (719 Core, 243 Data), 0 warnings; `src/` unchanged since the branch point |
| Rust tests | 152 passed (two can fail by chance, see "Risky") |
| Brain scenarios | 12 of 12 (one can fail by chance, see "Risky") |
| Old test scripts run against the new program | `today_search`, `listswitcher`, `repeat`, `steps`, `week` pass, with the changes noted below |
| New scripts | `rows-check`, `quickadd-check`, `edit-check`, `drag-check`, `keys-check` pass |
| Screen-reader names (`names-check.ps1`) | 23 differences in 12 states, explained below |

`old-ui-test.ps1` opens the panel by its screen-reader name instead of the tray, and for `listswitcher` writes the list
style into the database instead of using the Settings window. It also drops that script's "setting saved" check, which
could not fail in the old form either.

## Measurements next to the plan's section 1 (release build)

| Measure | C# 1.2.1 | Target | Rust now |
|---|---|---|---|
| Private memory at rest | about 48 MB | under 20 MB | 14.6 MB |
| Private memory, panel open, 7 tasks | not measured | under 35 MB | 33.4 MB (close to the limit) |
| Growth after 200 openings | not measured | under 3 MB | 2.0 MB (31.1 to 33.1; was 7.3 MB at Gate A) |
| Working set at rest | about 115 MB | under 50 MB | 37 MB |
| Start to visible pill (not a cold start) | 0.78 to 0.86 s | under 0.5 s | 0.20 s (five runs: 0.15 to 0.25) |
| Installed size | 160 MB | under 15 MB | 11.1 MB (test brain) |
| CPU at rest, idle movements on | 1.0 to 2.0 % of a core at Gate A | not higher than C# | **5.1 % in one 60 s run, over target** |
| CPU, panel open, 60 s | not measured | none | 1.1 % |
| Frames a second while opening and closing, 400 movements | | at least 55 | middle 64, highest 69, **lowest 35** |

The CPU figure depends on which idle movements happen in that minute (1.8 to 4.6 % at Gate A). It was not measured
side by side with C# again. (Corrected by the review: this said step R5.7 would make it quieter. R5.7 only stops the
animation timer while nothing moves; the cost of drawing one picture was a fault of its own. Fixed, see the end.)

## What differs or is missing

- Not built yet: opening by mouse, closing by clicking outside, reminder pill, focus pill, tray, Settings, installer.
  Because there is no reminder pill, a due reminder shows as the bar inside the panel.
- Drag: the floating copy is cut at the panel's edge, appears without the small bounce and vanishes without fading.
- Letter edges differ slightly from WPF, and the edit form sits 2 to 3 screen pixels lower from the title box down
  (probably WPF rounding every row to whole pixels; not proven). (Corrected by the review: the date button and "Add a
  step" were also 8 units too wide, a missed padding; that is fixed.)
- While a card is open, a screen reader hears only the card (the old program also read what was behind it).
- Screen-reader differences left: in the edit form, rows pushed off screen are not listed; "No date" and the weekday
  letters in the calendar; "Create" and the task counts inside the delete-list choices (the buttons have names); the
  list menu closes the drop-down behind it; chip counts while searching.

## Faults found and fixed in these sessions

- After a drop-down menu closed, the program swallowed every key.
- Screen readers were not told about changes made by a key press or click, nor which control had the keyboard.
- New movements (a face, a bar sliding in) could stay frozen until something else moved.

## Risky

- **One Rust test moves the real mouse and clicks** (`transparent_pixels_pass_clicks_to_the_window_behind`, copied from
  GlassFolders). It runs with every `check.ps1` and fails if the mouse is in use at that moment.
- The settings scenario "a bad shortcut says why" failed about 1 run in 5. The cause is not known; waiting longer did
  not help.
- The CPU figure and the lowest frame rate above.
- Not tried by hand: menus, right-click menus, hover, shake, row and bar animations, the calendar pop-up, a real click
  outside a pop-up, typing with an input method, scrolling a long list while dragging.
- The old `chipdrag` and `rowdrag` scripts were not run: they move the real mouse and need the owner's OK.
- Not tested: second monitor, sleep and wake, a changed screen scale, the update check, opening a real link.

## Pictures (C# left, Rust right; made-up tasks only)

![panel, dark](samples/panel-dark-both.png)
![panel, light](samples/panel-light-both.png)
![edit form](samples/edit-dark-both.png)
![new list](samples/newlist-dark-both.png)

## After the review

| Found | Now |
|---|---|
| While a dialog was open the program stood still: no animation, no reminders, no tray | Commands go to the brain only while the program holds nothing; `dialog-check.ps1` opens a dialog and counts the pictures drawn meanwhile |
| What the brain says when the panel opens came late | It is there with the panel; the same script checks it |
| No tooltip any more after a menu had been open | Fixed, unit test |
| Drawing the resting face cost about three times as much as needed | Equal pictures are no longer drawn, layers and gradients are kept, glows are one shape. Numbers below |
| Windows' light/dark and accent colour were only read at the start | Followed at once, checked in scenario `settings`. No step of the guide had this |
| A test moved and clicked the real mouse | It asks Windows which window is at a point and sends messages; the mouse stays where it is |
| The scenario "a bad shortcut says why" failed by chance | It depended on another program holding that shortcut. It now holds it itself |
| The panel was described for screen readers at every change, also with none running | Nothing is described until one asks |
| Closed cards and cleared lists stayed in memory | Let go of; a scenario counts them |
| Dragging a list chip did not scroll the row; the task list scrolled faster with more pictures a second | Both scroll at a fixed speed near the edge |
| Behind an open card the buttons did not look switched off | They do, with the opacity of the C# styles |
| A click on an empty spot took the keyboard away, so Esc and typing could act differently from C# | The keyboard stays where it was, as in WPF |
| 27 `unsafe` blocks in the program itself, against the code rules | All moved to `ti-win`; `ti-app` now has `forbid(unsafe_code)`, so the compiler checks it |

Numbers, all six copies running at the same moment for about a minute, idle movements on, percent of one core:

| | first copy | second copy |
|---|---|---|
| Before the review | 1.49 | 3.28 |
| Now | 0.64 | 0.73 |
| C# 1.2.1 | 0.64 | 0.55 |

Checked: `check.ps1 -Full` green (962 C# tests, 157 Rust tests, 12 scenarios); `uia-check`, `quickadd-check`,
`rows-check` and `dialog-check` pass; the face and info pictures were compared again (average difference under 0.5 of
255).

`edit-check` and `keys-check` pass. `drag-check` passes when the mouse is left alone; while it was being used it failed
or, with the new guard, stopped and said so. `names-check.ps1`: 22 differences (23 before), the same kinds as listed
under "What differs". The four pictures below are new.

`gate-a.ps1` again (release build):

| Measure | Target | Before the review | Now |
|---|---|---|---|
| Start to visible pill (middle of five) | under 0.5 s | 0.20 s | 0.24 s |
| Private memory at rest | under 20 MB | 14.6 MB | 13.9 MB |
| Working set at rest | under 50 MB | 37 MB | 35.8 MB |
| CPU over 60 s at rest, idle movements on | not higher than C# | 5.1 % in one run | 0.83 % |
| Frames a second while opening and closing: lowest / middle | at least 55 | 35 / 64 | **45 / 64, lowest still under** |
| Growth after 200 openings | under 3 MB | 2.0 MB (31.1 to 33.1) | **7.2 MB (21.2 to 28.4), over** |
| Installed size | under 15 MB | 11.1 MB | 11.1 MB |

**Is the growth a leak? No.** The version before the review and the new one ran side by side on hidden desktops, 400
openings each (800 movements, about 10 minutes), private memory read every 30 s:

| | 30 s | 150 s | 300 s | 450 s | 600 s | after the last opening | handles |
|---|---|---|---|---|---|---|---|
| Before the review | 39.2 | 44.5 | 48.4 | 44.8 | 45.9 | 33.5 MB | 464 to 474 |
| Now | 34.0 | 41.0 | 43.2 | 40.3 | 40.1 | 31.8 MB | 460 to 473 |

Both climb for about three minutes, then stay level, and give the memory back after the last opening. The new version
was lower at every reading. The 7.2 MB above comes from the low first reading (after two openings, before anything has
warmed up); it still misses the target as the plan measures it.
