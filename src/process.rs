//! Runs one shell command and makes sure that none of its processes outlive it.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, PipeReader, Read};
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crate::interrupt::Interrupt;
use crate::report::{Event, Format, Reporter};

#[cfg(windows)]
mod job;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use unix::{ProcessGroup, printable, shell};
#[cfg(windows)]
use windows::{ProcessGroup, printable, shell};

const POLL_INTERVAL: Duration = Duration::from_millis(10);
/// Time between the polite request to stop and the kill.
const TERMINATION_GRACE: Duration = Duration::from_secs(2);
/// Wait for remaining output once the command is gone.
const OUTPUT_GRACE: Duration = Duration::from_secs(1);
/// Longer lines are split, so that a command cannot fill the memory with a single line.
const MAX_LINE_BYTES: u64 = 64 * 1024;

pub enum CommandEnd {
    Exited(ExitStatus),
    TimedOut,
    Interrupted,
}

pub struct StopConditions<'a> {
    pub deadline: Option<Instant>,
    pub interrupt: &'a Interrupt,
}

impl StopConditions<'_> {
    fn check(&self) -> Option<CommandEnd> {
        if self.interrupt.received().is_some() {
            return Some(CommandEnd::Interrupted);
        }
        self.deadline.filter(|deadline| Instant::now() >= *deadline).map(|_| CommandEnd::TimedOut)
    }
}

/// How the commands of one task are run.
pub struct Shell<'a> {
    pub directory: PathBuf,
    /// Variables to set, or to remove where there is no value.
    pub variables: &'a BTreeMap<String, Option<String>>,
    pub task: &'a str,
    pub reporter: &'a Arc<Reporter>,
    pub stop: StopConditions<'a>,
    pub connection: Connection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    /// No input, and every line of output is reported with the name of the task.
    Captured,
    /// The command reads and writes the terminal directly.
    Terminal,
}

impl Shell<'_> {
    pub fn run(&self, command: &str) -> io::Result<CommandEnd> {
        if let Some(end) = self.stop.check() {
            return Ok(end);
        }
        match self.connection {
            Connection::Captured => self.run_captured(command),
            Connection::Terminal => self.run_on_terminal(command),
        }
    }

    fn run_captured(&self, command: &str) -> io::Result<CommandEnd> {
        let (output, output_writer) = io::pipe()?;
        // Both output streams share one pipe. With two, the order of the lines is lost.
        let mut command = self.command(command)?;
        command.stdin(Stdio::null()).stdout(output_writer.try_clone()?).stderr(output_writer);
        let mut group = ProcessGroup::spawn(command, self.connection)?;
        let output_closed = self.forward_output(output);
        let end = group.wait(&self.stop);
        // Kills background processes, which would otherwise keep the output open.
        drop(group);
        // Nothing is ever sent: this returns once the reader has dropped its sender.
        let _ = output_closed.recv_timeout(OUTPUT_GRACE);
        end
    }

    fn run_on_terminal(&self, command: &str) -> io::Result<CommandEnd> {
        let mut command = self.command(command)?;
        if self.reporter.format() == Format::Json {
            // Standard output is reserved for events.
            command.stdout(io::stderr());
        }
        let mut group = ProcessGroup::spawn(command, self.connection)?;
        let _handover = group.hand_over_terminal();
        group.wait_on_terminal(&self.stop)
    }

    fn command(&self, text: &str) -> io::Result<Command> {
        let mut command = shell(text, self.variables)?;
        command.current_dir(&self.directory);
        Ok(command)
    }

    /// Copies the output in the background. The returned channel closes when all of it was copied.
    fn forward_output(&self, output: PipeReader) -> Receiver<()> {
        let (open, closed) = mpsc::channel();
        let (task, reporter) = (self.task.to_owned(), Arc::clone(self.reporter));
        thread::spawn(move || {
            copy_lines(BufReader::new(output), &task, &reporter);
            drop(open);
        });
        closed
    }
}

fn set_variables(command: &mut Command, variables: &BTreeMap<String, Option<String>>) {
    for (name, value) in variables {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
}

impl ProcessGroup {
    fn wait(&mut self, stop: &StopConditions<'_>) -> io::Result<CommandEnd> {
        self.wait_with(stop, Self::try_wait)
    }

    fn wait_on_terminal(&mut self, stop: &StopConditions<'_>) -> io::Result<CommandEnd> {
        self.wait_with(stop, Self::try_wait_on_terminal)
    }

    fn wait_with(
        &mut self,
        stop: &StopConditions<'_>,
        poll: impl Fn(&mut Self) -> io::Result<Option<ExitStatus>>,
    ) -> io::Result<CommandEnd> {
        loop {
            if let Some(status) = poll(self)? {
                return Ok(CommandEnd::Exited(status));
            }
            if let Some(end) = stop.check() {
                self.terminate()?;
                return Ok(end);
            }
            thread::sleep(POLL_INTERVAL);
        }
    }

    /// Gives the processes a chance to clean up. Dropping the group kills them.
    fn terminate(&mut self) -> io::Result<()> {
        let give_up_at = Instant::now() + TERMINATION_GRACE;
        if self.ask_to_stop().is_err() {
            return Ok(());
        }
        while self.is_alive()? && Instant::now() < give_up_at {
            thread::sleep(POLL_INTERVAL);
        }
        Ok(())
    }
}

fn copy_lines(mut source: impl BufRead, task: &str, reporter: &Reporter) {
    let mut line = Vec::new();
    loop {
        line.clear();
        match source.by_ref().take(MAX_LINE_BYTES).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let line = line.strip_suffix(b"\n").unwrap_or(&line);
                reporter.emit(&Event::Output { task, line: &printable(line) });
            }
        }
    }
}
