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

- 960 automated tests green (717 Core, 243 Data), 0 build warnings. An Opus review of phases C to G found one real mistake in
  the update check (the 1 MB limit did not hold for a reply that gives no size); it is fixed.
- All UI scripts in `tools/ui-tests` were run one at a time: the 1.2.0 ones (repeat, snooze, today_search, steps, focus, week,
  update) and the older ones (drag placement, list switcher, row and chip dragging, settings, reminders, backups, first run).
  Results are in `docs/TESTING.md`. **Not run:** `p4a`/`p4f` (need the Ctrl+Alt+T shortcut, which another TaskIsland held),
  `p4d` (covers the screen), `p4e` (restarts Explorer), `p5f`.
- Compared with 1.1.0 at rest (5 minutes, empty database): private memory 49.1 MB to 50.5 MB, CPU not higher
  (0.115 % to 0.063 % of one core), 0 network connections with the update check off.
- Upgrade: a 1.1.0 database with 500 tasks opened by 1.2.0 keeps all 500, gets the new tables and a safety copy; 1.1.0 runs
  on that copy.
- Built from a clean, committed tree (`1.2.0+c0ed11e`). Microsoft Defender (signatures 1.467.70.0) scanned the portable zip,
  the publish folder and the installer: no threats found. The installer test passed (install without administrator mode,
  upgrade over the top with tasks kept, uninstall, reinstall); its last check against the real installed copy was skipped
  because TaskIsland is already installed on this PC.
- The update check against the real GitHub address made one connection (port 443) and closed it.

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

- `TaskIsland-Setup-1.2.1-x64.exe`: `B445C7BF5FF93D3E0451B9B7DC76C20214276DCAE34CD1248DE3E53D014A52F3`
- `TaskIsland-1.2.1-win-x64-portable.zip`: `F9131AF490181635A19EA5579FDA2F5BD1AC7ADF59FC0B38D4FCC4719B6652CE`

---

Developed by **RieSources** — https://rie-sources.com
