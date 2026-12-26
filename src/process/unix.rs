//! `sh` and process groups.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus};

use nix::sys::signal::{Signal, killpg};
use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
use nix::unistd::Pid;

use super::Connection;
use crate::terminal::Handover;

/// Values travel through the environment, so `sh` never interprets them as code.
pub fn shell(text: &str, variables: &BTreeMap<String, Option<String>>) -> io::Result<Command> {
    let mut command = Command::new("sh");
    command.arg("-c").arg(text);
    super::set_variables(&mut command, variables);
    Ok(command)
}

/// A line of output, without its line end.
pub fn printable(line: &[u8]) -> Cow<'_, [u8]> {
    line.into()
}

/// A shell and all processes started by it. Dropping it kills whatever is left.
pub struct ProcessGroup {
    leader: Child,
}

impl ProcessGroup {
    pub fn spawn(mut command: Command, _connection: Connection) -> io::Result<Self> {
        Ok(Self { leader: command.process_group(0).spawn()? })
    }

    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.leader.try_wait()
    }

    /// Nobody could continue a command that was stopped with Ctrl+Z, so it is continued at once.
    pub fn try_wait_on_terminal(&mut self) -> io::Result<Option<ExitStatus>> {
        match waitpid(self.id(), Some(WaitPidFlag::WNOHANG | WaitPidFlag::WUNTRACED))? {
            WaitStatus::Exited(_, code) => Ok(Some(ExitStatus::from_raw(code << 8))),
            WaitStatus::Signaled(_, signal, _) => Ok(Some(ExitStatus::from_raw(signal as i32))),
            WaitStatus::Stopped(..) => {
                killpg(self.id(), Signal::SIGCONT)?;
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    pub fn hand_over_terminal(&self) -> Option<Handover> {
        Handover::to(self.id())
    }

    /// Fails if the processes cannot be asked.
    pub fn ask_to_stop(&self) -> io::Result<()> {
        Ok(killpg(self.id(), Signal::SIGTERM)?)
    }

    pub fn is_alive(&mut self) -> io::Result<bool> {
        // Reaps the shell, which would otherwise count as a member of the group.
        self.leader.try_wait()?;
        Ok(killpg(self.id(), None).is_ok())
    }

    fn id(&self) -> Pid {
        Pid::from_raw(self.leader.id().cast_signed())
    }
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        // Fails when the group is already empty, which is the normal case.
        let _ = killpg(self.id(), Signal::SIGKILL);
        let _ = self.leader.wait();
    }
}
