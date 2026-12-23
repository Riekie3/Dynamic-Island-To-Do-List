//! Loads `TaskIsland.Brain.dll` and carries the messages between Rust and the C# logic.
//!
//! Rules (plan section 4.5): never call the brain while something here is borrowed; an event is only queued and handled
//! after the call has returned; state flows one way, from the brain to the windows; nobody frees the other side's memory;
//! nothing polls.

mod bridge;
mod messages;

pub use bridge::*;
pub use messages::*;
