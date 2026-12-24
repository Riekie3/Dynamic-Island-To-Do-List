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
