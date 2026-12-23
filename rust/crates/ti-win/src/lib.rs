//! Windows calls used by the app: tray, clipboard, dialogs, monitors, input method.
//!
//! `unsafe` Windows calls live here and in `ti-ui`; each block carries a `// SAFETY:` comment.

pub mod clipboard;
pub mod com;
pub mod desktop;
pub mod ime;
pub mod locale;
pub mod message_window;
pub mod monitors;
pub mod native_menu;
mod rect;
pub mod shell;
pub mod system;
pub mod tray;
pub mod wic;

pub use rect::PixelRect;
