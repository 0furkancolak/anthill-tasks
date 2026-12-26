//! `--watch`: runs again after changes until it is interrupted.

use std::process::Child;
use std::thread;
use std::time::Duration;

use crate::common::{INTERRUPT_EXIT_CODE, Run, Signal, TestProject, finish, send_signal, wait_until};

/// Several times longer than the interval between two looks at the files.
const TIME_TO_NOTICE: Duration = Duration::from_secs(1);
const TWO_TASKS: &str = r#"
[tasks.copy]
inputs = ["src/*"]
outputs = ["out"]
commands = ["cat src/* > out"]
[tasks.use]
deps = ["copy"]
inputs = ["out"]
commands = ["cat out >> uses"]
[tasks.other]
inputs = ["other"]
commands = ["cat other >> others"]
"#;

fn watched() -> (TestProject, Child) {
    let project = TestProject::new(TWO_TASKS);
    project.write("src/a", "1\n");
    project.write("other", "x\n");
    let child = project.command(&["--watch"]).spawn().unwrap();
    wait_for_text(&project, "uses", "1\n");
    wait_for_text(&project, "others", "x\n");
    (project, child)
}

fn wait_for_text(project: &TestProject, file: &str, expected: &str) {
    wait_until(&format!("{file} to become {expected:?}"), || {
        std::fs::read_to_string(project.path(file)).is_ok_and(|text| text == expected)
    });
}

fn stop(child: Child) -> Run {
    send_signal(&child, Signal::Interrupt);
    finish(child).assert_code(INTERRUPT_EXIT_CODE)
}

#[test]
fn a_change_runs_only_the_affected_tasks() {
    let (project, child) = watched();
    project.write("src/a", "2\n");
    wait_for_text(&project, "uses", "1\n2\n");
    project.write("src/b", "3\n");
    wait_for_text(&project, "uses", "1\n2\n2\n3\n");
    std::fs::remove_file(project.path("src/a")).unwrap();
    wait_for_text(&project, "uses", "1\n2\n2\n3\n3\n");
    let run = stop(child).assert_stdout("changed: src/a\n").assert_stdout("changed: src/b\n");
    assert_eq!(project.read("others"), "x\n");
    // Outputs written by the tasks themselves are no reason to run again.
    assert_eq!(run.stdout.matches("watching ").count(), 4, "{}", run.stdout);
}

#[test]
fn a_failure_or_a_broken_tasks_file_does_not_end_the_watch() {
    let (project, child) = watched();
    project.write("tasks.toml", "broken [");
    thread::sleep(TIME_TO_NOTICE);
    project.write("tasks.toml", &TWO_TASKS.replace("cat out >> uses", "cat out >> uses; exit 7"));
    wait_for_text(&project, "uses", "1\n1\n");
    project.write("tasks.toml", &TWO_TASKS.replace("cat out >> uses", "echo fixed >> uses"));
    wait_for_text(&project, "uses", "1\n1\nfixed\n");
    let run = stop(child).assert_stderr("TOML parse error");
    run.assert_stderr("task 'use': command 1 of 1 failed (exit status: 7)");
}

#[test]
fn a_change_during_a_run_is_not_lost() {
    let project = TestProject::new(
        "[tasks.a]\ninputs = ['in']\ncommands = ['cat in >> seen; echo x >> started; sleep 1']",
    );
    project.write("in", "1\n");
    let child = project.command(&["--watch"]).spawn().unwrap();
    project.wait_for("started");
    project.write("in", "2\n");
    wait_for_text(&project, "seen", "1\n2\n");
    stop(child);
}

#[test]
fn force_applies_only_to_the_first_round_and_mistakes_end_at_once() {
    let project = TestProject::new(TWO_TASKS);
    project.run(&["--watch", "nope"]).assert_code(2).assert_stderr("unknown task 'nope'");
    project.run(&["--watch", "--dry-run"]).assert_code(2).assert_stderr("cannot be combined");
    project.write("src/a", "1\n");
    project.write("other", "x\n");
    project.run(&[]).assert_code(0);
    let child = project.command(&["--watch", "--force"]).spawn().unwrap();
    wait_for_text(&project, "others", "x\nx\n");
    wait_for_text(&project, "uses", "1\n1\n");
    project.write("src/a", "2\n");
    wait_for_text(&project, "uses", "1\n1\n2\n");
    stop(child);
    assert_eq!(project.read("others"), "x\nx\n");
}
