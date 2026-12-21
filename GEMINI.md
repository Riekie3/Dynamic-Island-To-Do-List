# TaskIsland on the branch `rust-rebuild`

WPF to-do app for Windows 11 that is being rebuilt in Rust. The C# app in `src/` is the specification and stays as it is. In `CLAUDE.md` the "Never" list still counts; its "Current work" part (version 1.2.0, push per step) is about the C# app and does not.

- Follow `docs/PLAN-RUST-REBUILD.md`. Read sections 1 to 5, then only the current phase.
- `rust/PROGRESS.md` says which step is next.
- The rules are in section 2 of the plan. The three that matter most: commit locally and never push; write only in `rust/` and `docs/rust/`; never touch the owner's installed TaskIsland or its data.
- The owner is not a developer. Report in plain words, short, and say what you did not check.
