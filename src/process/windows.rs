//! `cmd` and job objects.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::{self, ErrorKind};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, ExitStatus};

use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

use super::Connection;
use super::job::Job;
use crate::terminal::Handover;

#[cfg(test)]
mod tests;

/// `cmd` puts the value of `%name%` into the command before it looks for these.
const UNSAFE_IN_VALUES: [char; 9] = ['"', '%', '&', '|', '<', '>', '^', '\r', '\n'];

pub fn shell(text: &str, variables: &BTreeMap<String, Option<String>>) -> io::Result<Command> {
    let text = text.trim_end();
    if text.contains(['\r', '\n']) {
        let problem = "on Windows a command must be a single line, because cmd ignores the others";
        return Err(io::Error::new(ErrorKind::InvalidInput, problem));
    }
    for (name, value) in variables {
        if value.as_ref().is_some_and(|value| value.contains(UNSAFE_IN_VALUES)) {
            let problem = format!(
                "cmd could run a part of the value of '{name}', which contains a quote, a line break or one of %&|<>^"
            );
            return Err(io::Error::new(ErrorKind::InvalidInput, problem));
        }
    }
    let mut command = Command::new("cmd.exe");
    // With /s, cmd removes the outer quotes and leaves everything between them as it is.
    command.args(["/d", "/s", "/c"]).raw_arg(format!("\"{text}\""));
    super::set_variables(&mut command, variables);
    Ok(command)
}

/// A line of output, without its line end. A console accepts nothing but valid UTF-8.
pub fn printable(line: &[u8]) -> Cow<'_, [u8]> {
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    match String::from_utf8_lossy(line) {
        Cow::Borrowed(_) => line.into(),
        Cow::Owned(text) => text.into_bytes().into(),
    }
}

/// A shell and all processes started by it. Dropping it kills whatever is left.
pub struct ProcessGroup {
    job: Job,
    leader: Child,
    connection: Connection,
}

impl ProcessGroup {
    /// A process in a group of its own does not notice Ctrl+C, which an interactive task needs.
    pub fn spawn(mut command: Command, connection: Connection) -> io::Result<Self> {
        let creation_flags = match connection {
            Connection::Captured => CREATE_NEW_PROCESS_GROUP,
            Connection::Terminal => 0,
        };
        let (job, leader) = Job::spawn(&mut command, creation_flags)?;
        Ok(Self { job, leader, connection })
    }

    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.leader.try_wait()
    }

    pub fn try_wait_on_terminal(&mut self) -> io::Result<Option<ExitStatus>> {
        self.leader.try_wait()
    }

    pub fn hand_over_terminal(&self) -> Option<Handover> {
        Handover::start()
    }

    /// Fails if the processes cannot be asked. Ctrl+Break is the only request that Windows can send
    /// to a single group. An interactive task is in the group of this program.
    pub fn ask_to_stop(&self) -> io::Result<()> {
        if self.connection == Connection::Terminal {
            return Err(ErrorKind::Unsupported.into());
        }
        // SAFETY: the call takes no pointers. The open handle of the leader keeps its number reserved.
        match unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, self.leader.id()) } {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    }

    pub fn is_alive(&mut self) -> io::Result<bool> {
        self.job.is_empty().map(|is_empty| !is_empty)
    }
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        // Closing the job would end the processes too, but only after the wait below.
        let _ = self.job.kill();
        let _ = self.leader.wait();
    }
}
