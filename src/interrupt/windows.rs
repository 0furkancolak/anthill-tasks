use std::io;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use windows_sys::Win32::System::Console::{CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows_sys::core::BOOL;

use crate::error::Error;

#[cfg(test)]
mod tests;

const NO_SIGNAL: u8 = 0;
/// The numbers that the C library of Windows gives to these events.
const SIGINT: u8 = 2;
const SIGBREAK: u8 = 21;
const HANDLED: BOOL = 1;

static RECEIVED: AtomicU8 = AtomicU8::new(NO_SIGNAL);
static CTRL_C_IS_FOR_TASK: AtomicBool = AtomicBool::new(false);

/// Remembers the signal that asked the program to stop.
pub struct Interrupt(());

impl Interrupt {
    /// Tasks live in their own process groups and do not see Ctrl+C, so the program
    /// has to stay alive after a signal and stop them itself.
    pub fn listen() -> Result<Self, Error> {
        // SAFETY: the handler is a function that lives as long as the program.
        if unsafe { SetConsoleCtrlHandler(Some(remember), 1) } == 0 {
            let cause = io::Error::last_os_error();
            return Err(Error::new(format!("cannot listen for interrupt signals: {cause}")));
        }
        Ok(Self(()))
    }

    pub fn received(&self) -> Option<u8> {
        Some(RECEIVED.load(Ordering::Relaxed)).filter(|signal| *signal != NO_SIGNAL)
    }
}

/// Windows calls this on a thread of its own. After a closed window it ends the program as soon as
/// this returns, and the job objects then end the tasks.
unsafe extern "system" fn remember(event: u32) -> BOOL {
    match event {
        CTRL_C_EVENT if CTRL_C_IS_FOR_TASK.load(Ordering::Relaxed) => {}
        CTRL_C_EVENT => RECEIVED.store(SIGINT, Ordering::Relaxed),
        _ => RECEIVED.store(SIGBREAK, Ordering::Relaxed),
    }
    HANDLED
}

/// While this exists, Ctrl+C only concerns the interactive task, which also receives it.
pub struct CtrlCForTask(());

impl CtrlCForTask {
    pub fn start() -> Self {
        CTRL_C_IS_FOR_TASK.store(true, Ordering::Relaxed);
        Self(())
    }
}

impl Drop for CtrlCForTask {
    fn drop(&mut self) {
        CTRL_C_IS_FOR_TASK.store(false, Ordering::Relaxed);
    }
}
