# TaskIsland

<p align="center">
  <img src="docs/design-reference-2.png" width="100%" alt="TaskIsland: island buddy, to-do lists, red-blink reminders, installer, MIT licence">
</p>

A Dynamic Island-style to-do list for Windows 11, by **RieSources** (https://rie-sources.com).

A small notch with a friendly face sits on your screen (top centre by default; drag it anywhere). Click it and it
stretches into a full to-do list: add, edit, tick and prioritise tasks, sort them into lists, set due dates and get
reminders. Click away and it folds back into the notch. It runs quietly from the system tray, starts with Windows and
comes back after sleep. Your tasks stay on your PC. If you allow it, the app asks GitHub once a day whether a new version exists; nothing about you is sent.

<p align="center">
  <img src="docs/screenshots/readme-panel-dark.png" width="400" alt="The TaskIsland panel, dark theme">
  <img src="docs/screenshots/readme-panel-light.png" width="400" alt="The TaskIsland panel, light theme">
</p>

<p align="center">
  <img src="docs/screenshots/readme-notch.png" width="420" alt="The resting notch with its face"><br>
  <em>Resting: the notch at the top of the screen. It blinks, looks around and reacts to what you do.</em>
</p>

<p align="center">
  <img src="docs/screenshots/readme-floating.png" width="340" alt="A round floating pill away from the edges">
  <img src="docs/screenshots/readme-side.png" width="340" alt="The pill docked to the left edge"><br>
  <em>Drag it anywhere: drop it away from the edges for a round floating pill, or near one to dock it there.</em>
</p>

<p align="center">
  <img src="docs/screenshots/readme-reminder.png" width="840" alt="A reminder: the island grows to half the screen with a red border"><br>
  <em>A reminder: the island grows to half the screen width with a blinking red border, plus a Windows notification.</em>
</p>

## Contents

- [Download](#download)
- [Install](#install)
- [How to use](#how-to-use)
- [Settings](#settings)
- [Your data](#your-data)
- [Uninstall](#uninstall)
- [Troubleshooting](#troubleshooting)
- [Status and known limits](#status-and-known-limits)
- [Build from source](#build-from-source)

## Download

Latest release **2.0.0** on the [Releases page](https://github.com/Riekie3/Dynamic-Island-To-Do-List/releases/latest):

| File | What it is |
|---|---|
| `TaskIsland-Setup-2.0.0-x64.exe` | **Installer (recommended).** Installs for your Windows user only. No administrator rights, no UAC prompt. |
| `TaskIsland-2.0.0-win-x64-portable.zip` | **Portable.** Unzip and run; nothing is installed. |

Requirements: Windows 11, 64-bit. Nothing else to install. (Windows 10 version 1809 or newer should work, but 2.0.0 has
not been tried there.)

Version 2 is the same island, rebuilt: **Rust** draws it and moves it, and the same **C#** logic as before keeps your
tasks. It is smaller and starts sooner than 1.2.1:

| | 1.2.1 | 2.0.0 |
|---|---|---|
| Time to appear | 1.2 s | 0.2 s |
| Memory while idle | 55 MB | 14 MB |
| Installed program | 160 MB | 11 MB |
| Installer | 54 MB | 6 MB |

**Check the files yourself.** Compare the SHA-256 hash of your download with these:

| File | SHA-256 |
|---|---|
| `TaskIsland-Setup-2.0.0-x64.exe` | `276fec24293e1a29143bd64e899cc90b706a57cd30a3a56c08f671a3bf424afb` |
| `TaskIsland-2.0.0-win-x64-portable.zip` | `6719f01402d99cdfce4c8f7e3b4d4941f6d30c18d85a20bc9dd519acb33cbf4c` |

In PowerShell: `Get-FileHash .\TaskIsland-Setup-2.0.0-x64.exe` shows the hash of your download.

### About antivirus warnings

Both 2.0.0 files were scanned with **Microsoft Defender** (no threats). They have not been scanned on VirusTotal; you can
upload them to [VirusTotal](https://www.virustotal.com) yourself. The files are **not code-signed** (by choice, it needs a
paid certificate), so Windows SmartScreen warns, and a machine-learning scanner may flag a new unsigned setup program. One
did for an earlier 1.0.0 test installer (1 of 68 vendors).

TaskIsland makes **one kind of network connection and only if you allow it** (a once-a-day question to GitHub whether a new
version exists, with nothing about you in it; off until you say Yes), installs **no hooks**, needs **no administrator
rights** and writes only to your own user folders. The complete source code is in this repository, and you can build the
same installer yourself (see [Build from source](#build-from-source)).

## Install

### Installer

1. Download `TaskIsland-Setup-2.0.0-x64.exe` and run it.
2. Windows SmartScreen may show "Windows protected your PC". Click **More info**, then **Run anyway**. (If Smart App
   Control is turned on, Windows may block unsigned apps entirely.)
3. Click through the installer. It installs to `%LocalAppData%\Programs\TaskIsland`, adds TaskIsland to the Start
   menu (a desktop icon is optional) and starts it at the end.
4. The notch appears at the top centre of your screen and a tray icon is added near the clock.

**Upgrading from 1.x:** quit TaskIsland (tray icon > **Exit**) and run the 2.0.0 installer. It installs into the same
place, removes the old version's files and keeps your tasks, settings, backups, shortcuts and "Start with Windows". To be
safe, export your tasks first (Settings > **Data**).

**Going back to 1.2.1:** uninstall (answer **No** to deleting your tasks), then install 1.2.1. The data format is the same.

### Portable

1. Unzip `TaskIsland-2.0.0-win-x64-portable.zip` to a **new** folder you keep, for example `Documents\TaskIsland`.
2. Double-click `TaskIsland.exe` (same SmartScreen note as above).
3. "Start with Windows" is on by default and points at that folder, so do not move the folder afterwards.

## How to use

### The notch

| Do this | What happens |
|---|---|
| **Click** the notch | It opens into the to-do panel. |
| **Drag** the notch | It follows the mouse anywhere on the screen. Drop it near an edge to stick there (top, bottom or a side); drop it in the middle for a round floating pill. |
| **Hover** over it | It shows how many tasks are left; hover a little longer to peek at your next task. |
| **Ctrl+Alt+T** (from any app) | Opens or closes the panel. You can change the shortcut in Settings. |
| Click outside, press **Esc** or click **✕** | The panel folds back into the notch. |

<p align="center">
  <img src="docs/screenshots/readme-face-happy.png" width="420" alt="The face smiling">
  <img src="docs/screenshots/readme-peek.png" width="420" alt="Hovering shows the next task"><br>
  <em>Left: the face reacts, for example it smiles when you tick a task. Right: hover to peek at the next task.</em>
</p>

### Tasks

- **Add:** type in "Add a new task…" and press **Enter** (or click the blue arrow). The chips next to the box choose the
  list and the priority (click the priority chip to cycle High / Medium / Low). The box stays focused, so you can add
  several in a row.
- **Tick:** click the circle. Ticked tasks stay for 2 seconds, then slide away into **Completed**.
- **Edit:** hover a task and click the pencil (or select it and press **F2**) to change its title, priority, notes, due
  date and time, and list. **Save** or **Cancel**.
- **Type the date:** "Call supplier tomorrow 3pm" or "Pay rent 25/12 every month" shows a preview line; **✕** ignores it.
- **Repeat:** the edit form has a **Repeat** row (Daily, Weekdays, Weekly, Monthly, Yearly). Ticking creates the next one.
- **Steps:** small steps inside a task (edit form). The row shows "2 of 5"; click it to unfold and tick them.
- **Delete:** hover a task and click the bin (or press **Delete**). An **Undo** bar appears for a few seconds.
- **Reorder:** drag a task up or down within its priority group, or select it and press **Alt+Up** / **Alt+Down**.
  The row lifts out and follows the pointer while the other rows slide aside to show where it will land.
- **Reorder lists:** drag a list chip (for example **Personal**) left or right in the list row; the chip lifts out and
  the other chips make room for it. Or right-click the chip > **Move left** / **Move right**.
- **Filter:** **Active**, **Completed** or **All** at the bottom. The bottom line shows totals and progress.
- **Clear completed:** the **…** menu at the top right.

<p align="center">
  <img src="docs/screenshots/readme-edit-dark.png" width="400" alt="Editing a task: priority, notes, due date, list"><br>
  <em>Editing a task.</em>
</p>

### Lists

- The chips under the title switch lists: **All**, **Personal**, **Office Work** and any you create. Each shows how
  many tasks are left.
- **＋** at the end of the chips creates a list (name and colour). **Right-click** a chip to rename it, change its
  colour, move it left or right, or delete it. The same is in Settings > **Lists**.
- **Ctrl+1…9** jumps to list 1-9, **Ctrl+0** to All, **Ctrl+Tab** / **Ctrl+Shift+Tab** to the next or previous list.
- **Prefer a drop-down?** Settings > Appearance > **Lists at the top** > **Drop-down** replaces the chips with one
  button that shows the current list. Click it to see all lists (arrow keys and Enter work too, Esc closes it). Each
  list in the menu has a **⋯** button (or right-click it) to rename, change colour, **Move up** / **Move down** or
  delete it, and **New list** sits at the bottom. Switch back to **Chips** any time; the order and the selected list stay.

### Today, search and focus

- **Today** (chip after All, **Ctrl+D**): everything overdue, then due today, from all lists.
- **Search** (magnifier or **Ctrl+F**): titles, notes and steps; **Esc** leaves it.
- **Focus timer:** right-click a task > **Start focus** (length in Settings > Behaviour). The island becomes a small pill with
  the minutes left; hover it for **Pause**, **+5 min**, **Stop**.
- **This week:** the **…** menu > **This week…** shows tasks done per day, your streak and focus time.

### Due dates and reminders

- Give a task a due date (and optionally a time) in the edit form. Overdue tasks show in red.
- When a task comes due, TaskIsland shows a Windows notification and the island grows across the screen with the task
  title and a blinking red border for 5 seconds. Hover keeps it open; **click it** to open that task's list.
- The reminder pill has **Done**, **10 min**, **1 hour** and **Tomorrow** buttons (**Snooze**), and stays 10 seconds.
- Optional early reminder ("Remind me before the due time": 5 minutes up to 1 day) in Settings > Behaviour.
- Tasks that came due while the PC was off are shown together on the next start.

### Tray icon

Left-click opens or closes the panel. Right-click for **Open TaskIsland**, **Expand / Collapse**, **Hide / Show** (the
notch), **Pause visibility**, **Settings…** and **Exit**.

## Settings

Open them from the tray icon (right-click > **Settings…**) or from the panel's **…** menu.

| Page | What you can change |
|---|---|
| **General** | Start with Windows, open expanded at start, collapse when clicking outside, collapse with Esc, always show the notch (off: it tucks into a thin sliver until you point at it). |
| **Appearance** | Theme (Dark, Light, System), accent colour, row size, lists at the top (chips side by side, or one drop-down menu), notch width, horizontal and vertical position, panel opacity, the mascot face, how often it pops up, companion, animations. |
| **Behaviour** | Which display, hide in full-screen apps, collapse by itself, come back after sleep, peek on hover, slide out ticked tasks, the open/close shortcut, and **Reminders**: on/off, early reminder, widen the island, **reminder width** (Compact, 30-75 % of the screen or full width) and **blink a red border**. |
| **Lists** | Your lists, where new tasks go (default list), what the notch counts. |
| **Data** | Daily backup, export and import (JSON), back up now, restore a backup, delete all backups, open the data folder, clear completed tasks, reset TaskIsland. |
| **About** | Version, credits and **Updates**: check once a day (off until you say Yes), **Check for updates**, **Skip this version**. |

<p align="center">
  <img src="docs/screenshots/readme-settings-reminders.png" width="420" alt="Settings: the Reminders section">
  <img src="docs/screenshots/readme-settings-appearance.png" width="420" alt="Settings: Appearance">
</p>

## Your data

- Everything is stored on your PC in `%LocalAppData%\TaskIsland`: the database (`Data`), daily backups (`Backups`, the
  last 3 are kept; copies made before a list is deleted are removed after 24 hours) and log files (`Logs`).
- Settings > **Data** can delete all backups without touching your tasks, or reset TaskIsland to its first-run state
  (this deletes all lists, tasks, settings and backups).
- Settings > **Data** exports everything to a JSON file and imports it again (merge or replace), for example to move to
  another PC.
- Your tasks never leave this PC. If you allow it (Settings > About, or the question the panel asks once), TaskIsland asks GitHub once a day
  whether a new version exists and tells you; nothing about you is sent, and nothing is downloaded or installed by itself.
  GitHub sees the PC's internet address, as with any website. Off by default.

## Uninstall

- **Installed:** Windows **Settings > Apps > Installed apps > TaskIsland > Uninstall**. It removes the program, the
  Start menu entry and "Start with Windows", then asks **"Also delete your tasks and backups?"**. **No** (the default)
  keeps them, so a later install finds them again. **Yes** deletes `%LocalAppData%\TaskIsland`.
- **Portable:** Settings > General, turn off **Start with Windows**; tray icon > **Exit**; delete the folder. To also
  delete your tasks, delete `%LocalAppData%\TaskIsland`.

## Troubleshooting

| Problem | Try this |
|---|---|
| "Windows protected your PC" | **More info** > **Run anyway**. The app is not code-signed yet. |
| An antivirus flags the installer | See [About antivirus warnings](#about-antivirus-warnings). Compare the SHA-256 hash, or use the portable zip. |
| The notch is gone | Tray icon > **Show** or **Resume visibility**. It also hides on purpose during full-screen videos, games and slide shows. |
| Ctrl+Alt+T does nothing | Another app may use it: Settings > Behaviour shows a warning; pick another shortcut. |
| The notch is on the wrong screen | Settings > Behaviour > **Show on display**. |
| Something else | Look in `%LocalAppData%\TaskIsland\Logs` and open an issue with the last lines of the newest log. |

## Status and known limits

**2.0.0 is the current release** (1.0.0 was the first full release). Details:
[docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md).

- 2.0.0 is new. It passes the automatic checks, but these have **not** been tried by hand yet: tray icon and
  notifications, the shortcut key, sleep, a second monitor, full-screen apps, Chinese typing, Narrator, 100 % and 150 %
  screen scale. If something is wrong, please open an issue.
- Differences from 1.x: the Settings window has a solid background instead of the frosted Windows 11 effect; text edges
  and row heights differ very slightly; a dragged task is cut off at the panel's edge and no longer bounces or fades; a
  screen reader may read a few names differently.
- Memory: about 14 MB private while resting and 34 MB with the panel open (working set about 39 MB while resting). After
  closing Settings it keeps 2 to 6 MB more, and a few animation frames are slower than the goal. Measured on one PC
  ([docs/rust/GATE-B.md](docs/rust/GATE-B.md)).
- Not code-signed (by choice), so SmartScreen warns on first run.
- Licence: [MIT](LICENSE). Free to use, copy and modify. Third-party parts: [notices](rust/THIRD-PARTY-NOTICES.txt).

Project documents: [PLAN](docs/PLAN.md) (design), [rebuild plan](docs/PLAN-RUST-REBUILD.md),
[TESTING](docs/TESTING.md) (1.x test checklist), [DEVLOG](docs/DEVLOG.md) (what was built when in 1.x).

## Build from source

Needs the .NET 10 SDK, Rust (stable, MSVC), the Visual Studio C++ build tools, Python 3 (for the checks) and Inno Setup 6
(for the installer).

```
powershell -File rust\tools\check.ps1 -Full     # formatting, warnings, all tests
powershell -File rust\tools\release.ps1         # program, installer and portable zip in rust\target\final
```

Where things are: `rust\` is the program (windows, drawing, animation); `src\` holds the C# logic, compiled into
`TaskIsland.Brain.dll`, and also the WPF screens of version 1.x, which 2.0.0 does not use.

Tech: Rust (Direct2D, AccessKit) · C# (.NET 10, compiled ahead of time) · SQLite · Windows 11 x64.

---

Developed by **RieSources** · https://rie-sources.com
