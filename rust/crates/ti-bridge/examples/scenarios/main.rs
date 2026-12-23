//! The bridge without a picture: each scenario starts the brain on its own new data folder, in its own process (a native
//! DLL cannot be unloaded), with hidden windows and a real message loop, and prints `ok` or `FAIL` per check.
//!
//! `scenarios` runs them all; `scenarios <name>` runs one.

mod harness;
mod list;

fn main() {
    harness::main(list::SCENARIOS);
}
