//! Tasks for `cmd`, which runs the commands on Windows, and what happens to their processes.

use std::process::{Command, Stdio};

use crate::common::{INTERRUPT_EXIT_CODE, Signal, TestProject, finish, send_signal, wait_until};

/// Starts a program that starts another one in the background, and writes the number of each.
const TREE: &str = r#"
[tasks.a]
inputs = ["*.ps1"]
commands = ["powershell -NoProfile -ExecutionPolicy Bypass -File parent.ps1"]
"#;
const PARENT: &str = "
$child = Start-Process ping -ArgumentList '-n 300 127.0.0.1' -NoNewWindow -PassThru
Write-Output 'both run'
[IO.File]::WriteAllText(\"$PWD\\pids\", \"$PID $($child.Id)`n\")
END
";

pub fn is_running(pid: &str) -> bool {
    let filter = format!("PID eq {pid}");
    let output = Command::new("tasklist").args(["/nh", "/fo", "csv", "/fi", &filter]).output().unwrap();
    String::from_utf8_lossy(&output.stdout).contains(&format!("\"{pid}\""))
}

fn tree(tasks: &str, end: &str) -> TestProject {
    let project = TestProject::for_cmd(tasks);
    project.write("parent.ps1", &PARENT.replace("END", end));
    project
}

#[track_caller]
fn assert_that_nothing_is_left(project: &TestProject) {
    let pids = project.wait_for("pids");
    assert_eq!(pids.split(' ').count(), 2, "{pids}");
    for pid in pids.split(' ') {
        wait_until(&format!("process {pid} to end"), || !is_running(pid));
    }
}

#[test]
fn is_running_recognizes_a_running_process() {
    assert!(is_running(&std::process::id().to_string()));
}

#[test]
fn a_finished_command_leaves_no_process() {
    let project = tree(TREE, "");
    project.run(&[]).assert_code(0).assert_stdout("[a] both run\n");
    assert_that_nothing_is_left(&project);
}

#[test]
fn a_timeout_leaves_no_process() {
    let project = tree(&TREE.replace("[tasks.a]", "[tasks.a]\ntimeout_secs = 10"), "Start-Sleep 300");
    project.run(&[]).assert_code(1).assert_stderr("timed out after 10 s");
    assert_that_nothing_is_left(&project);
}

#[test]
fn an_interrupt_leaves_no_process() {
    for kind in ["", "interactive = true"] {
        let project = tree(&TREE.replace("[tasks.a]", &format!("[tasks.a]\n{kind}")), "Start-Sleep 300");
        let child = project.command(&[]).stdin(Stdio::null()).spawn().unwrap();
        project.wait_for("pids");
        send_signal(&child, Signal::Interrupt);
        finish(child).assert_code(INTERRUPT_EXIT_CODE).assert_stderr("task 'a': interrupted");
        assert_that_nothing_is_left(&project);
    }
}

/// Unlike on other systems, where nobody is left to end them.
#[test]
fn a_killed_runner_leaves_no_process() {
    let project = tree(TREE, "Start-Sleep 300");
    let child = project.command(&[]).spawn().unwrap();
    project.wait_for("pids");
    send_signal(&child, Signal::Kill);
    assert_that_nothing_is_left(&project);
    finish(child);
}

#[test]
fn an_interactive_task_works_without_a_terminal() {
    let project = TestProject::for_cmd("[tasks.a]\ninteractive = true\ncommands = ['echo out']");
    let output = project.command(&["--json"]).stdin(Stdio::null()).output().unwrap();
    assert!(output.status.success());
    assert!(!String::from_utf8(output.stdout).unwrap().contains("out\r\n"), "events only");
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "out\r\n");
}

const WITH_VARIABLE: &str = r#"
[vars]
mode = "debug"
[tasks.a]
vars = ["mode"]
commands = ['echo %mode%', 'cd']
"#;

#[test]
fn cmd_reads_variables_and_never_runs_their_values() {
    let project = TestProject::for_cmd(WITH_VARIABLE);
    project.run(&[]).assert_code(0).assert_stdout("[a] debug\n");
    let run = project.run(&["--set", "mode=x & echo hacked > hacked"]).assert_code(1);
    let run = run.assert_stderr("cannot run command 1: cmd could run a part of the value of 'mode'");
    assert!(!run.stderr.contains("hacked"));
    assert!(!project.exists("hacked"));
}

#[test]
fn a_backslash_separates_directories_as_well() {
    let project = TestProject::for_cmd(
        "[tasks.a]\ninputs = ['src\\*.txt']\noutputs = ['out\\all']\n\
         commands = ['if not exist out mkdir out', 'copy /b src\\*.txt out\\all']",
    );
    project.write("src/one.txt", "1");
    project.run(&[]).assert_code(0);
    project.write("src/two.txt", "2");
    project.run(&[]).assert_code(0).assert_stdout("input added: src/two.txt");
    assert_eq!(project.read("out/all"), "12");
    project.run(&[]).assert_stdout("1 skipped");
}

#[test]
fn a_task_whose_output_is_a_link_runs_without_the_cache() {
    let project = TestProject::for_cmd(
        "[output_cache]\nmax_mb = 1\n[tasks.a]\noutputs = ['out']\n\
         commands = ['mkdir real out', 'mklink /j out\\link real']",
    );
    project.run(&[]).assert_code(0).assert_stderr("links are not cached on Windows");
}
