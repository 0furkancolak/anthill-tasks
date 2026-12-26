//! Behavior on a real terminal, which `script` provides.

use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::common::{TestProject, wait_until};

const PROGRAM: &str = env!("CARGO_BIN_EXE_anthill-tasks");
const CURSOR_QUERY: &str = "\x1b[6n";
const CURSOR_REPLY: &[u8] = b"\x1b[1;1R";
const CTRL_C: &[u8] = b"\x03";
const CTRL_Z: &[u8] = b"\x1a";

/// The exit code of `script` is that of the command.
#[cfg(target_os = "linux")]
fn script_command(command: &str) -> Command {
    let mut script = Command::new("script");
    script.args(["-qefc", command, "/dev/null"]);
    script
}

/// Other systems have the `script` of BSD, which takes the command as separate arguments.
#[cfg(not(target_os = "linux"))]
fn script_command(command: &str) -> Command {
    let mut script = Command::new("script");
    script.args(["-q", "/dev/null", "sh", "-c", command]);
    script
}

/// A terminal that answers the one question a program may ask it.
struct Terminal {
    script: Child,
    keyboard: Arc<Mutex<ChildStdin>>,
    screen: Arc<Mutex<String>>,
}

impl Terminal {
    fn run(project: &TestProject, arguments: &str) -> Self {
        Self::run_shell(project, &format!("{PROGRAM} {arguments}"))
    }

    fn run_shell(project: &TestProject, command: &str) -> Self {
        let mut script = script_command(&format!("stty cols 80 rows 24; {command}"))
            .current_dir(project.path("."))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let keyboard = Arc::new(Mutex::new(script.stdin.take().unwrap()));
        let screen = Arc::new(Mutex::new(String::new()));
        let mut output = script.stdout.take().unwrap();
        let terminal = Self { script, keyboard: Arc::clone(&keyboard), screen: Arc::clone(&screen) };
        thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(length @ 1..) = output.read(&mut buffer) {
                let text = String::from_utf8_lossy(&buffer[..length]).into_owned();
                if text.contains(CURSOR_QUERY) {
                    keyboard.lock().unwrap().write_all(CURSOR_REPLY).unwrap();
                }
                screen.lock().unwrap().push_str(&text);
            }
        });
        terminal
    }

    fn press(&self, keys: &[u8]) {
        let mut keyboard = self.keyboard.lock().unwrap();
        keyboard.write_all(keys).unwrap();
        keyboard.flush().unwrap();
    }

    /// Looks for the words one after another, because the display moves the cursor over spaces
    /// instead of writing them.
    #[track_caller]
    fn wait_for(&self, text: &str) {
        wait_until(&format!("{text:?} on the terminal"), || {
            let screen = self.screen();
            let mut rest = screen.as_str();
            text.split_whitespace().all(|word| {
                let found = rest.split_once(word);
                rest = found.map_or("", |(_, after)| after);
                found.is_some()
            })
        });
    }

    fn screen(&self) -> String {
        self.screen.lock().unwrap().clone()
    }

    /// Like closing the window.
    fn close(&mut self) {
        self.script.kill().unwrap();
        self.script.wait().unwrap();
    }

    #[track_caller]
    fn assert_exit_code(&mut self, expected: i32) {
        let status = self.script.wait().unwrap();
        assert_eq!(status.code(), Some(expected), "{}", self.screen());
    }
}

const SLOW: &str = "[tasks.slow]\ncommands = ['echo before; sleep 1; echo after']";

#[test]
fn shows_running_tasks_while_they_run() {
    let project = TestProject::new(SLOW);
    let mut terminal = Terminal::run(&project, "");
    terminal.wait_for("0/1 done, 1 running");
    terminal.assert_exit_code(0);
    terminal.wait_for("[slow] after");
    terminal.wait_for("1 ran, 0 skipped");
}

#[test]
fn shows_no_progress_when_it_is_unwanted_or_would_only_flicker() {
    let project = TestProject::new(SLOW);
    let mut terminal = Terminal::run(&project, "--no-progress");
    terminal.assert_exit_code(0);
    terminal.wait_for("1 ran, 0 skipped");
    assert!(!terminal.screen().contains("running"), "{}", terminal.screen());
    let mut terminal = Terminal::run(&project, "");
    terminal.assert_exit_code(0);
    terminal.wait_for("0 ran, 1 skipped");
    assert!(!terminal.screen().contains(CURSOR_QUERY));
}

#[test]
fn a_closed_terminal_ends_the_run_in_an_orderly_way() {
    let project = TestProject::new("[tasks.slow]\ncommands = ['sleep 300']");
    // The inner shell outlives the terminal to tell how the program ended. The outer one must not:
    // macOS tells the other processes only once the first process of the terminal is gone.
    let command = format!("sh -c 'trap : HUP; {PROGRAM}; echo $? > code'; true");
    let mut terminal = Terminal::run_shell(&project, &command);
    terminal.wait_for("0/1 done, 1 running");
    terminal.close();
    assert_eq!(project.wait_for("code"), "129");
}

const ASKING: &str = r#"
[tasks.ask]
interactive = true
commands = ["[ -t 0 ] && [ -t 1 ] && touch busy; printf 'name? '; read name; echo $name > answer; rm busy"]
[tasks.other]
commands = ["sleep 0.5; [ ! -e busy ]"]
"#;

#[test]
fn an_interactive_task_gets_the_terminal_for_itself() {
    let project = TestProject::new(ASKING);
    let mut terminal = Terminal::run(&project, "-j4");
    terminal.wait_for("name? ");
    assert!(project.exists("busy"), "both ends are a terminal");
    terminal.wait_for("done other run ask name? ");
    // Nobody could continue a stopped task, so Ctrl+Z must not make the program hang.
    terminal.press(CTRL_Z);
    terminal.press(b"Ada\n");
    terminal.assert_exit_code(0);
    assert_eq!(project.read("answer"), "Ada\n");
}

#[test]
fn ctrl_c_ends_an_interactive_task_as_a_failure() {
    let project = TestProject::new(ASKING);
    let mut terminal = Terminal::run(&project, "ask");
    terminal.wait_for("name? ");
    terminal.press(CTRL_C);
    terminal.assert_exit_code(1);
    project.run(&["-n", "ask"]).assert_stdout("no successful run recorded");
}

#[test]
fn an_interactive_task_can_be_interrupted_from_outside_and_works_without_a_terminal() {
    let project = TestProject::new("[tasks.a]\ninteractive = true\ncommands = ['echo out; cat']");
    let output = project.command(&["--json"]).stdin(Stdio::null()).output().unwrap();
    assert!(output.status.success());
    assert!(!String::from_utf8(output.stdout).unwrap().contains("out\n"), "events only");
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "out\n");

    let project =
        TestProject::new("[tasks.a]\ninteractive = true\ncommands = ['echo x > started; sleep 300']");
    let child = project.command(&[]).stdin(Stdio::null()).spawn().unwrap();
    project.wait_for("started");
    crate::common::send_signal(&child, crate::common::Signal::Terminate);
    crate::common::finish(child).assert_code(143).assert_stderr("task 'a': interrupted");
}
