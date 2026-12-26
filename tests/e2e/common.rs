//! A throwaway project in which the real program is run.

use std::fs;
use std::path::PathBuf;
use std::process::{self, Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
const WAIT_LIMIT: Duration = Duration::from_secs(20);

/// The exit code after `Signal::Interrupt`.
pub const INTERRUPT_EXIT_CODE: i32 = if cfg!(windows) { 149 } else { 130 };

#[derive(Debug, Clone, Copy)]
pub enum Signal {
    /// Ctrl+C. On Windows Ctrl+Break, because Ctrl+C cannot be sent to a single program.
    Interrupt,
    #[cfg(unix)]
    Terminate,
    Kill,
}

pub struct TestProject {
    root: PathBuf,
}

pub struct Run {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl TestProject {
    pub fn new(tasks: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("anthill-tasks-e2e-{}-{id}", process::id()));
        fs::create_dir_all(&root).unwrap();
        let project = Self { root };
        project.write("tasks.toml", tasks);
        project
    }

    /// For commands that `cmd` should read itself.
    #[cfg(windows)]
    pub fn for_cmd(tasks: &str) -> Self {
        let project = Self::new("");
        fs::write(project.path("tasks.toml"), tasks).unwrap();
        project
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    pub fn write(&self, relative: &str, contents: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        #[cfg(windows)]
        if relative.ends_with(".toml") {
            let scripts = crate::sh_scripts::directory(&self.root);
            return fs::write(path, crate::sh_scripts::with_scripts(contents, &scripts)).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    pub fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).unwrap()
    }

    pub fn remove(&self, relative: &str) {
        fs::remove_file(self.path(relative)).unwrap();
    }

    pub fn exists(&self, relative: &str) -> bool {
        self.path(relative).exists()
    }

    pub fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_anthill-tasks"));
        command.args(arguments).current_dir(&self.root).stdout(Stdio::piped()).stderr(Stdio::piped());
        // Lets `send_signal` reach this program without reaching the tests.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP,
        );
        command
    }

    pub fn run(&self, arguments: &[&str]) -> Run {
        self.command(arguments).output().unwrap().into()
    }

    /// Waits until a file has content and returns it.
    pub fn wait_for(&self, relative: &str) -> String {
        let mut contents = String::new();
        wait_until(relative, || {
            contents = fs::read_to_string(self.path(relative)).unwrap_or_default();
            contents.ends_with('\n')
        });
        contents.trim().to_owned()
    }
}

impl Drop for TestProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
        #[cfg(windows)]
        let _ = fs::remove_dir_all(crate::sh_scripts::directory(&self.root));
    }
}

impl From<Output> for Run {
    fn from(output: Output) -> Self {
        Self { code: output.status.code(), stdout: text(output.stdout), stderr: text(output.stderr) }
    }
}

/// The standard library words the end of a program differently on Windows.
fn text(output: Vec<u8>) -> String {
    let text = String::from_utf8(output).unwrap();
    if cfg!(windows) { text.replace("(exit code: ", "(exit status: ") } else { text }
}

impl Run {
    #[track_caller]
    pub fn assert_code(self, expected: i32) -> Self {
        assert_eq!(self.code, Some(expected), "stdout:\n{}\nstderr:\n{}", self.stdout, self.stderr);
        self
    }

    #[track_caller]
    pub fn assert_stdout(self, expected: &str) -> Self {
        assert!(self.stdout.contains(expected), "{expected:?} is not in stdout:\n{}", self.stdout);
        self
    }

    #[track_caller]
    pub fn assert_stderr(self, expected: &str) -> Self {
        assert!(self.stderr.contains(expected), "{expected:?} is not in stderr:\n{}", self.stderr);
        self
    }
}

#[track_caller]
pub fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT_LIMIT;
    while !condition() {
        assert!(Instant::now() < deadline, "gave up waiting for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(unix)]
pub fn send_signal(child: &Child, signal: Signal) {
    let name = match signal {
        Signal::Interrupt => "-INT",
        Signal::Terminate => "-TERM",
        Signal::Kill => "-KILL",
    };
    let status = Command::new("kill").args([name, &child.id().to_string()]).status().unwrap();
    assert!(status.success());
}

#[cfg(windows)]
pub fn send_signal(child: &Child, signal: Signal) {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
    use windows_sys::Win32::System::Threading::TerminateProcess;

    use std::os::windows::io::AsRawHandle;

    let result = match signal {
        Signal::Interrupt => unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, child.id()) },
        Signal::Kill => unsafe { TerminateProcess(child.as_raw_handle(), 1) },
    };
    assert_ne!(result, 0, "{}", std::io::Error::last_os_error());
}

pub fn finish(child: Child) -> Run {
    child.wait_with_output().unwrap().into()
}
