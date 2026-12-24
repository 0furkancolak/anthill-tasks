//! Runs one shell command and makes sure that none of its processes outlive it.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;

use crate::console;
use crate::interrupt::Interrupt;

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

pub fn run_shell(
    command: &str,
    directory: &Path,
    task: &str,
    stop: &StopConditions<'_>,
) -> io::Result<CommandEnd> {
    if let Some(end) = stop.check() {
        return Ok(end);
    }
    let mut group = ProcessGroup::spawn(command, directory)?;
    let output_closed = forward_output(&mut group.leader, task);
    let end = group.wait(stop);
    // Kills background processes, which would otherwise keep the output open.
    drop(group);
    // Nothing is ever sent: this returns once every reader has dropped its sender.
    let _ = output_closed.recv_timeout(OUTPUT_GRACE);
    end
}

/// A shell and all processes started by it. Dropping it kills whatever is left.
struct ProcessGroup {
    leader: Child,
}

impl ProcessGroup {
    fn spawn(command: &str, directory: &Path) -> io::Result<Self> {
        let leader = Command::new("sh")
            .arg("-c")
            .arg(command)
            .current_dir(directory)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()?;
        Ok(Self { leader })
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

/// Copies the output in the background. The returned channel closes when all of it was copied.
fn forward_output(child: &mut Child, task: &str) -> Receiver<()> {
    let (open, closed) = mpsc::channel();
    if let Some(stdout) = child.stdout.take() {
        spawn_reader(stdout, io::stdout(), task, open.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_reader(stderr, io::stderr(), task, open);
    }
    closed
}

fn spawn_reader(
    source: impl Read + Send + 'static,
    destination: impl Write + Send + 'static,
    task: &str,
    open: Sender<()>,
) {
    let task = task.to_owned();
    thread::spawn(move || {
        copy_lines(BufReader::new(source), destination, &task);
        drop(open);
    });
}

fn copy_lines(mut source: impl BufRead, mut destination: impl Write, task: &str) {
    let mut line = Vec::new();
    loop {
        line.clear();
        match source.by_ref().take(MAX_LINE_BYTES).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => console::task_output(&mut destination, task, line.strip_suffix(b"\n").unwrap_or(&line)),
        }
    }
}
