use std::io::{self, IsTerminal};
use std::os::windows::io::AsRawHandle;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Console::{CONSOLE_MODE, GetConsoleMode, SetConsoleMode};

use crate::interrupt::CtrlCForTask;

/// A Ctrl+C that ended the task may reach this program a moment later.
const CTRL_C_DELAY: Duration = Duration::from_millis(100);

/// Whether this program may read from the terminal. Windows has no background jobs.
pub fn is_in_foreground() -> bool {
    io::stdin().is_terminal()
}

/// While this exists, Ctrl+C is left to the task.
pub struct Handover {
    /// Restored at the end because a killed program may leave the console in a strange mode.
    modes: Vec<(HANDLE, CONSOLE_MODE)>,
    _ctrl_c: CtrlCForTask,
}

impl Handover {
    /// Does nothing without a terminal, for example in CI.
    pub fn start() -> Option<Self> {
        if !is_in_foreground() {
            return None;
        }
        let streams = [io::stdin().as_raw_handle(), io::stdout().as_raw_handle()];
        let modes = streams.into_iter().filter_map(|stream| Some((stream, console_mode(stream)?))).collect();
        Some(Self { modes, _ctrl_c: CtrlCForTask::start() })
    }
}

impl Drop for Handover {
    fn drop(&mut self) {
        for (stream, mode) in &self.modes {
            // SAFETY: the standard streams of this program stay open until it ends.
            unsafe { SetConsoleMode(*stream, *mode) };
        }
        thread::sleep(CTRL_C_DELAY);
    }
}

/// `None` if the stream is not a console.
fn console_mode(stream: HANDLE) -> Option<CONSOLE_MODE> {
    let mut mode = 0;
    // SAFETY: the handle is a standard stream and `mode` outlives the call.
    (unsafe { GetConsoleMode(stream, &mut mode) } != 0).then_some(mode)
}
