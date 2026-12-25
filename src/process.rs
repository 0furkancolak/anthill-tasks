//! Runs one shell command and makes sure that none of its processes outlive it.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, PipeReader, PipeWriter, Read};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;

use crate::interrupt::Interrupt;
use crate::report::{Event, Reporter};

const POLL_INTERVAL: Duration = Duration::from_millis(10);
/// Time between the polite SIGTERM and SIGKILL.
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
}

impl Shell<'_> {
    pub fn run(&self, command: &str) -> io::Result<CommandEnd> {
        if let Some(end) = self.stop.check() {
            return Ok(end);
        }
        let (output, output_writer) = io::pipe()?;
        let mut group = ProcessGroup::spawn(self.command(command, output_writer)?)?;
        let output_closed = self.forward_output(output);
        let end = group.wait(&self.stop);
        // Kills background processes, which would otherwise keep the output open.
        drop(group);
        // Nothing is ever sent: this returns once the reader has dropped its sender.
        let _ = output_closed.recv_timeout(OUTPUT_GRACE);
        end
    }

    /// Both output streams share one pipe. With two, the order in which lines were written is lost.
    fn command(&self, text: &str, output: PipeWriter) -> io::Result<Command> {
        let mut command = Command::new("sh");
        command.arg("-c").arg(text).current_dir(&self.directory);
        command.stdin(Stdio::null()).stdout(output.try_clone()?).stderr(output);
        // Values travel through the environment, so the shell never interprets them as code.
        for (name, value) in self.variables {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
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

/// A shell and all processes started by it. Dropping it kills whatever is left.
struct ProcessGroup {
    leader: Child,
}

impl ProcessGroup {
    fn spawn(mut command: Command) -> io::Result<Self> {
        Ok(Self { leader: command.process_group(0).spawn()? })
    }

    fn wait(&mut self, stop: &StopConditions<'_>) -> io::Result<CommandEnd> {
        loop {
            if let Some(status) = self.leader.try_wait()? {
                return Ok(CommandEnd::Exited(status));
            }
            if let Some(end) = stop.check() {
                self.terminate()?;
                return Ok(end);
            }
            thread::sleep(POLL_INTERVAL);
        }
    }

    /// Gives the processes a chance to clean up. The final SIGKILL happens on drop.
    fn terminate(&mut self) -> io::Result<()> {
        let give_up_at = Instant::now() + TERMINATION_GRACE;
        let _ = killpg(self.id(), Signal::SIGTERM);
        while self.is_alive()? && Instant::now() < give_up_at {
            thread::sleep(POLL_INTERVAL);
        }
        Ok(())
    }

    fn is_alive(&mut self) -> io::Result<bool> {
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

fn copy_lines(mut source: impl BufRead, task: &str, reporter: &Reporter) {
    let mut line = Vec::new();
    loop {
        line.clear();
        match source.by_ref().take(MAX_LINE_BYTES).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let line = line.strip_suffix(b"\n").unwrap_or(&line);
                reporter.emit(&Event::Output { task, line });
            }
        }
    }
}
