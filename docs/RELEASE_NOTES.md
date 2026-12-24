# TaskIsland 2.0.0 (installer + portable)

TaskIsland 2 is the same island, rebuilt: Rust draws it, and the same C# logic as before keeps your tasks.

## Lighter and quicker

- Time to appear: 0.2 s (1.2.1: 1.2 s)
- Memory while idle: 14 MB (1.2.1: 55 MB)
- Installed program: 11 MB (1.2.1: 160 MB)
- Installer: 6 MB (1.2.1: 54 MB)

Measured on one Windows 11 PC, before the last fixes of the review. 2.0.0 is new: if something is wrong, please open an
issue on GitHub.

## Installing over 1.2.1 or earlier

Close TaskIsland (tray icon, Exit), then run the setup. It installs into the same place, deletes the old version's files
and keeps your tasks, settings, backups, shortcuts and "Start with Windows". The file is not code-signed, so Windows may
show "Windows protected your PC": More info, then Run anyway.

To be safe, export your tasks first (Settings > Data). To go back: uninstall (answer **No** to deleting your tasks), then
install 1.2.1. The data format is unchanged.

## Differences

- The Settings window has a solid background instead of the frosted Windows 11 effect.
- Text edges and row heights differ very slightly.
- A dragged task is cut off at the panel's edge and no longer bounces or fades.
- A screen reader may read a few names differently.

Not yet tried by hand: tray icon and notifications, the shortcut key, sleep, a second monitor, full-screen apps, Chinese
typing, Narrator, 100 % and 150 % screen scale.

## SHA-256

```
276fec24293e1a29143bd64e899cc90b706a57cd30a3a56c08f671a3bf424afb  TaskIsland-Setup-2.0.0-x64.exe
6719f01402d99cdfce4c8f7e3b4d4941f6d30c18d85a20bc9dd519acb33cbf4c  TaskIsland-2.0.0-win-x64-portable.zip
```

---

# TaskIsland 1.2.1 (installer + portable)

A Dynamic Island-style to-do list for Windows 11 (x64), by **RieSources** (https://rie-sources.com).

## Fixed in 1.2.1

- If saving failed while a focus timer was stopped, the timer pill could stay on screen. It now closes, and the app still
  tries to record your minutes.
- The release text shown under **Settings > About** now drops invisible text-direction characters and no longer cuts an
  emoji in half.

## New since 1.1.0 (from 1.2.0)

- **Snooze and Done on reminders.** The reminder pill has buttons: **Done**, **10 min**, **1 hour**, **Tomorrow** (9:00). It
  stays 10 seconds and while the mouse is on it. With the panel open the same buttons appear in a bar. A snoozed task shows
  "Snoozed to 3:10 PM".
- **Repeating tasks.** Never, Daily, Weekdays, Weekly, Monthly, Yearly. Ticking a task creates the next one; un-ticking by
  mistake removes it again.
- **Type the date while adding.** "Call supplier tomorrow 3pm" or "Pay rent 25/12 every month": a preview line shows what
  will happen, and **✕** ignores it.
- **Today view** (a chip after All, **Ctrl+D**): overdue first, then today, from all lists. The notch can count Today.
- **Search** (magnifier or **Ctrl+F**): titles, notes and steps, all words in any order, matches highlighted.
- **Steps** inside a task: add, reorder and tick small steps; the row shows "2 of 5".
- **Focus timer.** Right-click a task > **Start focus** (15, 25, 45 or 60 minutes). The island shows a small pill with a ring
  and the minutes left; hover it for Pause, +5 min and Stop. At the end: a notification and **Done / Another 25 min / Close**.
- **This week.** A card in the **…** menu with tasks done per day, a streak (weekends do not break it) and focus time, plus
  one note a week when you open the panel (can be turned off).
- **Check for updates.** Off until you say Yes. Then TaskIsland asks GitHub once a day whether a new version exists and tells
  you; nothing about you is sent and nothing is downloaded or installed by itself. Settings > About has **Check for updates**,
  **Open download page** and **Skip this version**.

## Your promise changed in one place

Before: "TaskIsland never connects to the internet." Now: your tasks never leave this PC; if you allow it, the app asks GitHub
once a day whether a new version exists. GitHub sees your PC's internet address, as with any website. It is off until you
answer Yes to the question the panel asks once (or switch it on in Settings > About).

## Upgrading

Exit TaskIsland from the tray menu, then run the new installer over the old one. Tasks and settings stay (same data
folder, `%LocalAppData%\TaskIsland`). The installer refuses to run while TaskIsland is open. From 1.2.0 the database does
not change. From 1.1.0 or older, the first start upgrades the database and first writes a safety copy next to your backups
(`Backups\pre-upgrade-v2-….db`).

## Going back to 1.1.0

1.1.0 cannot read the upgraded database. To go back: exit TaskIsland, install 1.1.0, then in `%LocalAppData%\TaskIsland`
replace `Data\taskisland.db` with the `pre-upgrade-….db` copy from `Backups` (rename it to `taskisland.db`). Tasks you added
or changed since upgrading are not in that copy. (Checked: 1.1.0 refuses the upgraded database with a clear message and runs fine on the safety copy.)

## Install (recommended)

1. **If you run an older portable copy:** Exit it from the tray menu first (the installer asks you to close it anyway).
2. Run `TaskIsland-Setup-1.2.1-x64.exe`. It is **not code-signed**, so SmartScreen may say "Windows protected your
   PC": click **More info**, then **Run anyway**. (Smart App Control, if turned on, can block unsigned apps.)
3. It installs to `%LocalAppData%\Programs\TaskIsland`, adds a Start menu entry (desktop icon optional) and starts
   TaskIsland at the end. Your tasks from an older version are found again: the data folder is the same
   (`%LocalAppData%\TaskIsland`).
4. "Start with Windows" moves over to the installed copy on its first start. You can then delete the old portable
   folder (if you run the portable copy again, it takes "Start with Windows" back).

Upgrading later: run a newer installer over the top; tasks and settings stay.

## Or portable

Unzip `TaskIsland-1.2.1-win-x64-portable.zip` somewhere permanent and run `TaskIsland.exe` (same SmartScreen note).
"Start with Windows" is on by default and points at that folder, so do not move it afterwards.

Installing needs no administrator rights, no internet connection and no .NET install (the runtime is included), either way.

## What it does

- A pill/notch with a little face; click it and it stretches into a to-do list, then folds back.
- Lists (Personal, Office Work, your own), priorities, due dates with reminders, drag to reorder, undo for deletes.
- Tray icon, global hotkey Ctrl+Alt+T, start with Windows (optional), one instance only.
- Settings: themes, accent colour, panel opacity, companion face on/off, reminder width and blink, JSON export/import,
  daily backups, backup deletion and a full reset.
- Data stays on your PC in `%LocalAppData%\TaskIsland`. The only network connection the app can make is the optional once-a-day question to GitHub whether a new version exists (new in 1.2.0, off until you say Yes; nothing about you is sent).

## Checks done for this release

- 962 automated tests green (719 Core, 243 Data), 0 build warnings.
- UI scripts rerun for 1.2.1: `focus` passed in full; `update` passed its first 31 checks, including the release text, and
  then stopped because TaskIsland could not be kept in front (the last checks, about the daily notice and the real GitHub
  address, did not run). The other UI scripts were **not** rerun; their 1.2.0 results are in `docs/TESTING.md`.
- Built from a clean, committed tree (`1.2.1+7638d3f`). Microsoft Defender (signatures 1.467.72.0) scanned the portable zip,
  the publish folder and the installer: no threats found. The installer test passed (install without administrator mode,
  upgrade over the top with tasks kept, uninstall, reinstall); its last check against the real installed copy was skipped
  because TaskIsland is already installed on this PC.
- Speed, memory and the upgrade from 1.1.0 were measured for 1.2.0 and not repeated: 1.2.1 does not change the database.

## Known limits (please tell us what you see)

- **Memory:** about 50 MB private, working set about 115 MB (the original target was 70 MB; most of it is shared .NET and
  WPF code). A 4K screen and a second monitor have not been measured.
- The face's random animations use a little CPU; Settings > Appearance > "Face pops up on its own" turns it down or off.
  While a focus timer runs they are off.
- The update check remembers the version it found only while TaskIsland runs; after a restart the notice returns at the next
  daily check.
- Sleep, hibernate, reboot auto-start, multi-monitor and display-scaling behaviour is being verified in real use.
  If something goes wrong, check `%LocalAppData%\TaskIsland\Logs`.
- Not code-signed (see the README). Licence: MIT (see LICENSE).

## Remove it

- **Installed:** Windows Settings > Apps > Installed apps > TaskIsland > Uninstall. It asks whether to delete your tasks
  and backups too (default No).
- **Portable:** Settings > General, untick **Start with Windows**; Exit from the tray menu; delete the folder. To also
  delete your tasks and backups, delete `%LocalAppData%\TaskIsland`.

## SHA-256

- `TaskIsland-Setup-1.2.1-x64.exe`: `40F45C8FFDBDE8F8E15CFA91427991B30819B9BD8D56808458E0EEC783AB8AE4`
- `TaskIsland-1.2.1-win-x64-portable.zip`: `47CCD576B35399CA9FE6A5D409CACE17ABEFDA1467410935EDE6037FF58924F6`

---

Developed by **RieSources** — https://rie-sources.com
