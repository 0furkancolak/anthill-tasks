//! Broken input, failing tasks, timeouts, interruptions and leftover processes.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::common::{INTERRUPT_EXIT_CODE, Signal, TestProject, finish, send_signal, wait_until};

#[cfg(unix)]
const SIGTERM_EXIT_CODE: i32 = 143;

/// The `sh` of Git needs a while to start.
const TIMEOUT_SECS: u32 = if cfg!(windows) { 5 } else { 1 };

/// Writes the number of the background process that was started last.
#[cfg(unix)]
const WRITE_PID: &str = "echo $! > pid";
/// The `sh` of Git counts processes in its own way. The number that Windows uses is only final
/// once `sleep` has replaced the copy of the shell that starts it.
#[cfg(windows)]
const WRITE_PID: &str = "until grep -q sleep /proc/$!/cmdline; do sleep 0.1; done; cat /proc/$!/winpid > pid";

/// A killed process may stay visible as a zombie until its new parent collects it.
#[cfg(unix)]
fn is_running(pid: &str) -> bool {
    let output = Command::new("ps").args(["-o", "stat=", "-p", pid]).output().unwrap();
    let state = String::from_utf8(output.stdout).unwrap();
    !state.trim().is_empty() && !state.trim().starts_with('Z')
}

#[cfg(windows)]
fn is_running(pid: &str) -> bool {
    crate::cmd_tasks::is_running(pid)
}

#[test]
fn reports_invalid_files_with_exit_code_two() {
    for (tasks, message) in [
        ("[tasks.a", "tasks.toml: "),
        ("[tasks.a]\ndeps = ['b']\n[tasks.b]\ndeps = ['a']", "dependency cycle: a -> b -> a"),
        ("[tasks.a]\ndeps = ['b']", "task 'a' depends on unknown task 'b'"),
    ] {
        let run = TestProject::new(tasks).run(&[]).assert_code(2).assert_stderr(message);
        assert_eq!(run.stdout, "");
    }
}

#[test]
fn reports_missing_and_oversized_files_and_unknown_targets() {
    let project = TestProject::new("[tasks.a]\ncommands = ['true']");
    project.run(&["-f", "none.toml"]).assert_code(2).assert_stderr("cannot read none.toml");
    project.run(&["nope"]).assert_code(2).assert_stderr("unknown task 'nope'");
    project.write("big.toml", &"#".repeat(1024 * 1024 + 1));
    project.run(&["-f", "big.toml"]).assert_code(2).assert_stderr("larger than");
}

#[test]
fn a_failure_names_the_task_and_stops_the_rest() {
    let project = TestProject::new(
        r#"
        [tasks.bad]
        commands = ["true", "exit 3"]
        [tasks.after]
        deps = ["bad"]
        commands = ["touch after"]
        [tasks.unrelated]
        commands = ["touch unrelated"]
        [tasks.z_group]
        deps = ["unrelated"]
        "#,
    );
    let run = project.run(&["-j1"]).assert_code(1);
    let run = run.assert_stderr("task 'bad': command 2 of 2 failed (exit status: 3)");
    run.assert_stdout("0 ran, 0 skipped, 1 failed, 3 not finished");
    assert!(!project.exists("after"));
    assert!(!project.exists("unrelated"));
    project.run(&["bad"]).assert_code(1).assert_stdout("no successful run recorded");
}

#[test]
fn a_failure_erases_the_older_success() {
    let project = TestProject::new(
        r#"
        [tasks.build]
        inputs = ["in"]
        outputs = ["out"]
        commands = ["cat in > out", "grep -q good in"]
        "#,
    );
    project.write("in", "good\n");
    project.run(&[]).assert_code(0);
    project.write("in", "broken\n");
    project.run(&[]).assert_code(1);
    project.write("in", "good\n");
    project.run(&[]).assert_code(0).assert_stdout("1 ran");
    assert_eq!(project.read("out"), "good\n");
}

#[test]
fn missing_inputs_and_outputs_are_failures() {
    let project = TestProject::new("[tasks.a]\ninputs = ['in']\noutputs = ['out']\ncommands = ['true']");
    project.run(&[]).assert_code(1).assert_stderr("task 'a': input 'in' does not exist");
    project.run(&["-n"]).assert_code(1).assert_stdout("error  a  input 'in' does not exist");
    project.write("in", "");
    let created_nothing = "task 'a': commands succeeded but did not create: out";
    project.run(&[]).assert_code(1).assert_stderr(created_nothing);
    project.run(&[]).assert_code(1).assert_stderr(created_nothing);
}

#[test]
fn a_dry_run_explains_every_task_even_when_one_would_fail() {
    let project = TestProject::new(
        r#"
        [tasks.a]
        inputs = ["nope"]
        commands = ["true"]
        [tasks.b]
        commands = ["true"]
        [tasks.c]
        deps = ["a", "b"]
        commands = ["true"]
        [tasks.d]
        deps = ["c"]
        "#,
    );
    let dry = project.run(&["-n"]).assert_code(1);
    let dry = dry.assert_stdout("error  a  input 'nope' does not exist\n");
    let dry = dry.assert_stdout("run    b  no successful run recorded\n");
    dry.assert_stdout("block  c  cannot run without: a\n").assert_stdout("block  d  cannot run without: c\n");
    project.run(&["-j2"]).assert_code(1).assert_stderr("task 'a': input 'nope' does not exist");
    project.run(&["-n", "b"]).assert_code(0);
}

#[cfg(unix)]
#[test]
fn an_unreadable_output_is_a_failure_and_is_not_recorded() {
    let project = TestProject::new("[tasks.a]\noutputs = ['pipe']\ncommands = ['rm -f pipe; mkfifo pipe']");
    project.run(&[]).assert_code(1).assert_stderr("not a regular file");
    project.run(&["-n"]).assert_code(0).assert_stdout("no successful run recorded");
}

#[test]
fn a_timeout_kills_every_process_of_the_task() {
    let project = TestProject::new(&format!(
        r#"
        [tasks.slow]
        timeout_secs = {TIMEOUT_SECS}
        commands = ["trap '' TERM; sleep 300 & {WRITE_PID}; wait; sleep 300"]
        "#,
    ));
    let started = Instant::now();
    project.run(&[]).assert_code(1).assert_stderr(&format!("task 'slow': timed out after {TIMEOUT_SECS} s"));
    assert!(started.elapsed() < Duration::from_secs(15));
    let pid = project.wait_for("pid");
    wait_until("the background process to end", || !is_running(&pid));
    project.run(&["-n"]).assert_stdout("no successful run recorded");
}

#[test]
fn an_interrupt_stops_the_task_and_does_not_record_it() {
    let signals = [
        (Signal::Interrupt, INTERRUPT_EXIT_CODE),
        #[cfg(unix)]
        (Signal::Terminate, SIGTERM_EXIT_CODE),
    ];
    for (signal, exit_code) in signals {
        // Exits with 0 when asked to stop, which must not be mistaken for success.
        let project = TestProject::new(&format!(
            r#"
            [tasks.slow]
            commands = ["trap 'exit 0' TERM; sleep 300 & {WRITE_PID}; wait"]
            [tasks.z_next]
            deps = ["slow"]
            commands = ["touch next"]
            "#,
        ));
        let child = project.command(&[]).spawn().unwrap();
        let pid = project.wait_for("pid");
        send_signal(&child, signal);
        let run = finish(child).assert_code(exit_code).assert_stderr("task 'slow': interrupted");
        run.assert_stdout("0 ran, 0 skipped, 2 not finished");
        wait_until("the background process to end", || !is_running(&pid));
        assert!(!project.exists("next"));
        project.run(&["-n"]).assert_stdout("run    slow    no successful run recorded");
    }
}

#[test]
fn a_killed_runner_leaves_no_record_of_the_running_task() {
    let project = TestProject::new(
        r#"
        [tasks.a]
        inputs = ["in"]
        commands = ["if grep -q slow in; then echo $$ > pid; exec sleep 300; fi"]
        "#,
    );
    project.write("in", "fast\n");
    project.run(&[]).assert_code(0);
    project.write("in", "slow\n");
    // Without pipes: the surviving task would keep them open.
    let mut child = project.command(&[]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let pid = project.wait_for("pid");
    send_signal(&child, Signal::Kill);
    child.wait().unwrap();
    // SIGKILL cannot be handled, so this one documented case needs a manual cleanup. On Windows the
    // job object ends the task.
    if cfg!(unix) {
        Command::new("kill").args(["-KILL", &pid]).status().unwrap();
    }
    project.write("in", "fast\n");
    project.run(&["-n"]).assert_stdout("no successful run recorded");
}

#[test]
fn background_processes_of_a_finished_command_are_killed() {
    let project = TestProject::new(&format!("[tasks.a]\ncommands = ['sleep 300 & {WRITE_PID}']"));
    let started = Instant::now();
    project.run(&[]).assert_code(0);
    assert!(started.elapsed() < Duration::from_secs(15));
    let pid = project.wait_for("pid");
    wait_until("the background process to end", || !is_running(&pid));
}

#[test]
fn a_second_run_in_the_same_project_is_refused() {
    let project = TestProject::new("[tasks.a]\ncommands = ['echo x > started; sleep 300']");
    let first = project.command(&[]).spawn().unwrap();
    project.wait_for("started");
    project.run(&[]).assert_code(2).assert_stderr("another anthill-tasks is already running");
    send_signal(&first, Signal::Interrupt);
    finish(first).assert_code(INTERRUPT_EXIT_CODE);
}

#[test]
fn damaged_records_only_cause_a_new_run() {
    let project = TestProject::new("[tasks.a]\ncommands = ['true']");
    project.write(".anthill-tasks/state.toml", "damaged [");
    project.run(&[]).assert_code(0).assert_stderr("ignoring unreadable records").assert_stdout("1 ran");
    project.run(&[]).assert_stdout("1 skipped");
}
