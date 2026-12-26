//! `retries`, `verify_outputs` and `only`.

use std::env::consts::OS;
use std::time::{Duration, Instant};

use crate::common::TestProject;

#[test]
fn a_flaky_task_is_tried_again() {
    let project = TestProject::new(
        "[tasks.a]\nretries = 2\ncommands = ['echo x >> tries; [ $(wc -l < tries) -ge 3 ]']",
    );
    let run = project.run(&[]).assert_code(0);
    let run = run.assert_stdout("retry a: command 1 of 1 failed (exit status: 1), attempt 2 of 3");
    run.assert_stdout("attempt 3 of 3").assert_stdout("1 ran, 0 skipped");
}

#[test]
fn retries_end_and_each_attempt_has_its_own_time_limit() {
    let project = TestProject::new(
        "[tasks.a]\nretries = 1\ntimeout_secs = 1\ncommands = ['echo x >> tries; sleep 300']",
    );
    let started = Instant::now();
    project.run(&[]).assert_code(1).assert_stderr("task 'a': timed out after 1 s");
    assert!(started.elapsed() >= Duration::from_secs(2));
    assert_eq!(project.read("tries"), "x\nx\n");
}

const VERIFIED: &str = "[tasks.a]\nverify_outputs = true\noutputs = ['out']\ncommands = ['echo good > out']";

#[test]
fn an_edited_output_is_noticed_when_asked() {
    let project = TestProject::new(VERIFIED);
    project.run(&[]).assert_code(0);
    project.run(&[]).assert_stdout("1 skipped");
    project.write("out", "edited\n");
    project.run(&["-n"]).assert_stdout("run    a  outputs were changed after the last run");
    project.run(&[]).assert_stdout("1 ran");
    assert_eq!(project.read("out"), "good\n");
}

#[test]
fn records_without_output_hashes_lead_to_one_more_run() {
    let project = TestProject::new(VERIFIED);
    project.run(&[]).assert_code(0);
    let state = project.read(".anthill-tasks/state.toml");
    let old_state: Vec<&str> = state.lines().filter(|line| !line.starts_with("outputs = ")).collect();
    assert_ne!(old_state.len(), state.lines().count());
    project.write(".anthill-tasks/state.toml", &old_state.join("\n"));
    project.run(&[]).assert_stdout("outputs were not recorded by the last run").assert_stdout("1 ran");
    project.run(&[]).assert_stdout("1 skipped");
}

#[test]
fn tasks_for_other_platforms_are_skipped_but_do_not_block() {
    let other = if OS == "macos" { "linux" } else { "macos" };
    let project = TestProject::new(&format!(
        r#"
        [tasks.there]
        only = "{other}"
        inputs = ["missing"]
        commands = ["touch there"]
        [tasks.both]
        only = ["linux", "macos", "windows"]
        deps = ["there"]
        commands = ["touch both"]
        "#
    ));
    project.run(&["-n"]).assert_code(0).assert_stdout(&format!("skip   there  only for {other}"));
    let run =
        project.run(&["--force"]).assert_code(0).assert_stdout(&format!("skip  there: only for {other}"));
    run.assert_stdout("1 ran, 1 skipped");
    assert!(project.exists("both") && !project.exists("there"));
    project.run(&["--list"]).assert_stdout(&format!("there  (only {other})"));
}
