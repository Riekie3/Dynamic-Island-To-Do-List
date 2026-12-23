# Bridge example

Proof that a Rust program can use TaskIsland's C# logic without WPF and without the .NET runtime. It has no picture: it opens a hidden window, runs one scenario and checks each answer.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File docs\rust\bridge-example\run.ps1
```

About 40 seconds. It must end with `RESULT failed=0`. It uses a new folder under `%TEMP%\taskisland-bridge-example`, never the owner's data. While it runs it registers `Ctrl+Alt+T` for a few seconds, if that is free.

| File | What it shows |
|---|---|
| `brain/TaskIsland.Brain.csproj` | the C# files of `src/`, linked unchanged, as a native DLL |
| `brain/Compat.cs` | stand-ins for the few WPF types those files use |
| `brain/Host.cs` | how C# talks to Rust; one timer for all timers; `await` returns to the UI thread |
| `brain/Exports.cs` | the exported functions; start order; commands; the panel message; the wait for a row's leave animation |
| `host/src/bridge.rs` | the Rust half |
| `host/src/main.rs` | the scenario: add, tick, delete, undo, export with a dialog, name check inside a dialog, lock and unlock, errors |

It is a sample, not the product: the panel message has six fields per row, and only the commands of the scenario exist.
