//! TaskIsland: the program. The windows are Rust, the task logic is the C# brain.

#![windows_subsystem = "windows"]
// The program file is called TaskIslandRust.exe during the rebuild.
#![allow(non_snake_case)]

#[cfg(all(feature = "final-identity", feature = "dev-tools"))]
compile_error!("the features final-identity and dev-tools must not be used together");

fn main() {}
