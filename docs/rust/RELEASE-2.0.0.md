TaskIsland 2 is the same island, rebuilt: Rust draws it, and the same C# logic as before keeps your tasks.

**This is a test release.** It passes the automatic checks, but it has not been used day to day yet. 1.2.1 stays the
version offered by the update check until this one has been tried.

## Lighter

| | 1.2.1 | 2.0.0 |
|---|---|---|
| Time to appear | 1.2 s | 0.2 s |
| Memory while idle | 55 MB | 14 MB |
| Installed size (program files) | 160 MB | 11 MB |
| Installer | 54 MB | 6 MB |

Measured on one Windows 11 PC, before the last fixes of the review.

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
