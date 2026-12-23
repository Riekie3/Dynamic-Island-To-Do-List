# Control gallery (R3.8)

`TaskIslandRust --demo gallery --theme dark|light` (add `--snap <file>` for a picture). Pictures are made in
`rust\shots\gallery-dark.png` and `gallery-light.png` (not committed). Compared on 2026-12-23 with fresh `--snap`
pictures of C# 1.2.1: panel (dark, light), edit form (dark), settings (general, appearance).

Match (sizes within about 1 px at 125%, same colours by eye): round add button, Cancel/Save style buttons, choice
chips, list chips, priority chips, check circle, title and notes fields.

Differences and gaps:

- Settings controls are not built yet: the square option buttons, sliders, on/off switches, side menu (session 14).
- Due-date button, task row, filter switch at the bottom and search bar are built with their screens (sessions 8 and 9).
- The C# `--snap` does not capture pop-ups, so the calendar, menu and tooltip were compared with the XAML only.
- Calendar: arrow keys move over the days; in C# one tabs to each day.
- The keyboard ring has not been compared with the C# app side by side.
