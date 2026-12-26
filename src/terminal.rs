//! Hands the terminal to a task and takes it back.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::{Handover, is_in_foreground};
#[cfg(windows)]
pub use windows::{Handover, is_in_foreground};
