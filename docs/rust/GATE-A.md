# Gate A: the resting island with faces (sessions 1 to 5)

Date 2026-12-23. Branch `rust-rebuild` (local, not pushed). The owner asked to carry on with sessions 6 to 10 without
waiting here, so the Opus review of this gate has not happened yet. It can be done at any time on this report.

## The three checks of the guide

| Check | Asked | Result |
|---|---|---|
| Pictures of the island (R2.7) | same size, 1 px, colours within 3 of 255 away from edges | 18 pictures (mini, info, sleepy, no mascot, 12 faces): worst difference 3 of 255; window place as C# in 4 of 4 cases |
| A click 20 px beside the pill | reaches the window underneath | left, right and below: yes (`WindowFromPoint`); on the pill: the island |
| 50 openings of the empty panel, Release | at least 55 frames a second, growth under 3 MB | 100 movements: lowest 55.2, middle 64, highest 69.4; growth 2.2 MB (19.0 after 2 openings, 21.2 after 50) |

Frames are counted by the program's own timer while the island moves, not measured on the screen.
Scripts: `rust/tools/gate-a.ps1`, `rust/tools/compare.ps1`, `rust/tools/flat-diff.py`, `rust/tools/uia-check.ps1`.

## Measurements next to the plan's section 1

| Measure (Release, panel closed) | C# 1.2.1 | Target | Rust now |
|---|---|---|---|
| Private memory at rest | about 48 MB | under 20 MB | 15.4 MB |
| Working set at rest | about 115 MB | under 50 MB | 37 MB |
| Growth after 200 openings (empty panel) | not measured | under 3 MB | **7.3 MB, over target** (19.0 → 26.3) |
| Start to visible pill (not a cold start) | 0.78 to 0.86 s | under 0.5 s | 0.15 s (five runs: 0.15 to 0.23) |
| Installed size | 160 MB | under 15 MB | 10.6 MB (exe and two DLLs, test brain) |
| CPU at rest, idle movements on | 1.0 to 2.0 % of a core | not higher than C# | **1.8 to 4.6 %, higher** |

CPU side by side over 120 s on the same data: C# 1.03 % and Rust 1.8 % with full motion, C# 2.01 % and Rust 2.99 % as
Windows is set on this PC. With the idle movements held off, Rust uses 16 ms in 20 s. The cost is drawing: the whole
window is painted again in software for every step of a mascot movement. Step R5.7 (quiet at rest) is the place for it.
The panel is still empty, so memory and speed with tasks on screen are not known yet.

**Memory over a longer run (added later):** 15 minutes of `--demo cycle:600`, private memory each minute:
33.6, 35.0, 36.7, 38.3, 38.4, 38.4, 38.7, 38.9, 38.9, 39.0, 39.0, 38.9, 38.9, 39.1, 40.2 MB. It climbs for about four
minutes, then stays near 39 MB (+1.8 MB over the last eleven minutes), so it is not growing without end. Handles
crept from 264 to 285, threads stayed 20 to 22. These numbers are with full motion and are higher than the rest
measurements above; the last minute's step and the handle creep are worth watching again with real rows (R4).

## What works

The program starts, shows the island where the C# app does, with the same faces and info pill, follows the brain's
faces and idle movements, opens an empty panel in the demos, takes pictures, is found by a screen reader, ends itself
for a second start, and says so in a message box when its DLL is missing.

## What differs or is missing

- No mouse or keyboard yet, no tray, no settings window, no panel contents (later sessions).
- Edges of shapes and letters differ slightly from WPF (under 1 % of pixels).

## Risky

- The memory growth and the CPU figure above.
- A crash at every normal exit was found and fixed: a shared Direct2D object was released while the process was ending.
- Not tested: second monitor, sleep and wake, a changed screen scale, the sleepy face by its 60-minute timer, the
  update check against GitHub, opening a real link.

## Pictures (C# left, Rust right; made-up tasks only)

![resting](samples/mini-dark-both.png)
![info pill](samples/info-dark-both.png)
![happy](samples/face-happy-both.png)
![sleepy](samples/face-sleepy-both.png)
