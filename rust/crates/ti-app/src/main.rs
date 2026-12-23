//! TaskIsland: the program. The windows are Rust, the task logic is the C# brain.

#![windows_subsystem = "windows"]
// The program file is called TaskIslandRust.exe during the rebuild.
#![allow(non_snake_case)]

#[cfg(all(feature = "final-identity", feature = "dev-tools"))]
compile_error!("the features final-identity and dev-tools must not be used together");

mod app;
#[cfg(any(debug_assertions, feature = "dev-tools"))]
mod gallery;
// The island has parts (hover, reminders, life moves' callers) that later phases call.
#[allow(dead_code)]
mod island;
mod options;
// Parts of the panel come with later steps.
#[allow(dead_code)]
mod panel;
mod snap;

use std::io::Write;
use std::path::PathBuf;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::{HSTRING, w};

/// The data folder: `TASKISLAND_ROOT` for tests, else the folder of the rebuild (never the installed app's).
fn root() -> PathBuf {
    if let Some(set) = std::env::var_os("TASKISLAND_ROOT").filter(|v| !v.is_empty()) {
        return PathBuf::from(set);
    }
    let local = std::env::var_os("LOCALAPPDATA").unwrap_or_default();
    let name = if cfg!(feature = "final-identity") {
        "TaskIsland"
    } else {
        "TaskIsland-RustDev"
    };
    PathBuf::from(local).join(name)
}

pub fn error_box(text: &str) {
    // SAFETY: both strings live for the call.
    unsafe {
        MessageBoxW(
            None::<HWND>,
            &HSTRING::from(text),
            w!("TaskIsland"),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn log_crash(root: &std::path::Path, text: &str) {
    let folder = root.join("Logs");
    let _ = std::fs::create_dir_all(&folder);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("crash-rust.log"));
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{text}");
    }
}

fn main() {
    let root = root();
    let crash_root = root.clone();
    std::panic::set_hook(Box::new(move |info| {
        log_crash(&crash_root, &info.to_string());
        error_box(&format!(
            "TaskIsland ran into a problem and has to close.\n\n{info}"
        ));
    }));
    let options = options::Options::parse(std::env::args().skip(1), options::DEV);
    let code = match app::run(root, options) {
        Ok(code) => code,
        Err(error) => {
            error_box(&format!("TaskIsland could not start.\n\n{error}"));
            1
        }
    };
    std::process::exit(code);
}
