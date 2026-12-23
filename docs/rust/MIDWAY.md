# Midway check: the panel (sessions 6 to 10)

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
side by side with C# again. Quietening it is step R5.7.

## What differs or is missing

- Not built yet: opening by mouse, closing by clicking outside, reminder pill, focus pill, tray, Settings, installer.
  Because there is no reminder pill, a due reminder shows as the bar inside the panel.
- Drag: the floating copy is cut at the panel's edge, appears without the small bounce and vanishes without fading.
- The edit form's date button and "Add a step" sit about 3 px differently; letter edges differ slightly from WPF.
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
