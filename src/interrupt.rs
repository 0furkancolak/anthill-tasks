//! Notices requests to stop, such as Ctrl+C.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::Interrupt;
#[cfg(windows)]
pub use windows::{CtrlCForTask, Interrupt};
