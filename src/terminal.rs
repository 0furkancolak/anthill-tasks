//! Hands the terminal to another process group and takes it back.

use std::io::{self, IsTerminal, Stdin};

use nix::sys::signal::{SigSet, Signal, killpg};
use nix::sys::termios::{SetArg, Termios, tcgetattr, tcsetattr};
use nix::unistd::{Pid, getpgrp, tcgetpgrp, tcsetpgrp};

/// Whether this program may read from the terminal. A background job would be stopped for trying.
pub fn is_in_foreground() -> bool {
    let input = io::stdin();
    input.is_terminal() && tcgetpgrp(&input).is_ok_and(|group| group == getpgrp())
}

/// While this exists, key presses and Ctrl+C go to another process group.
pub struct Handover {
    input: Stdin,
    /// Restored at the end because a killed program may leave the terminal in a strange mode.
    modes: Termios,
}

impl Handover {
    /// Does nothing without a terminal, for example in CI.
    pub fn to(group: Pid) -> Option<Self> {
        let input = io::stdin();
        if !is_in_foreground() {
            return None;
        }
        let modes = tcgetattr(&input).ok()?;
        set_foreground_group(&input, group).ok()?;
        // The group was stopped if it tried to read before it got the terminal.
        let _ = killpg(group, Signal::SIGCONT);
        Some(Self { input, modes })
    }
}

impl Drop for Handover {
    fn drop(&mut self) {
        let _ = set_foreground_group(&self.input, getpgrp());
        let _ = tcsetattr(&self.input, SetArg::TCSADRAIN, &self.modes);
    }
}

/// Changing the group from the background raises SIGTTOU, which would stop this program.
fn set_foreground_group(input: &Stdin, group: Pid) -> nix::Result<()> {
    let mut blocked = SigSet::empty();
    blocked.add(Signal::SIGTTOU);
    blocked.thread_block()?;
    let result = tcsetpgrp(input, group);
    blocked.thread_unblock()?;
    result
}
