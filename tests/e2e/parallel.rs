//! Parallelism, the job limit and the output of tasks that run side by side.

use crate::common::TestProject;

/// Each task waits for the other one, so they can only succeed side by side.
const RENDEZVOUS: &str = r#"
[tasks.a]
timeout_secs = 10
commands = ["touch a; until [ -e b ]; do sleep 0.01; done"]
[tasks.b]
timeout_secs = 10
commands = ["touch b; until [ -e a ]; do sleep 0.01; done"]
"#;

#[test]
fn independent_tasks_run_at_the_same_time() {
    TestProject::new(RENDEZVOUS).run(&["-j2"]).assert_code(0).assert_stdout("2 ran");
}

#[test]
fn the_job_limit_is_respected() {
    let task = |name| {
        // mkdir fails if another task is inside at the same time.
        format!("[tasks.{name}]\ncommands = ['mkdir busy && sleep 0.05 && rmdir busy']\n")
    };
    let project = TestProject::new(&["a", "b", "c", "d"].map(task).concat());
    project.run(&["--jobs", "1"]).assert_code(0).assert_stdout("4 ran");
}

#[test]
fn a_running_task_may_finish_after_another_one_failed() {
    let project = TestProject::new(
        r#"
        [tasks.bad]
        commands = ["until [ -e started ]; do sleep 0.01; done; exit 1"]
        [tasks.good]
        commands = ["touch started; sleep 0.3"]
        "#,
    );
    project.run(&["-j2"]).assert_code(1).assert_stdout("1 ran, 0 skipped, 1 failed");
    project.run(&["good"]).assert_stdout("1 skipped");
}

#[test]
fn output_lines_carry_the_task_name() {
    let project = TestProject::new("[tasks.a]\ncommands = ['echo out; echo err >&2; printf unfinished']");
    let run = project.run(&[]).assert_code(0);
    run.assert_stdout("[a] out\n").assert_stdout("[a] err\n").assert_stdout("[a] unfinished\n");
}

#[test]
fn normal_and_error_output_keep_the_order_in_which_they_were_written() {
    let project =
        TestProject::new("[tasks.a]\ncommands = ['echo 1; echo 2 >&2; echo 3; echo 4 >&2; echo 5; false']");
    let run = project.run(&[]).assert_code(1).assert_stdout("[a] 1\n[a] 2\n[a] 3\n[a] 4\n[a] 5\n");
    assert_eq!(run.stderr, "error: task 'a': command 1 of 1 failed (exit status: 1)\n");
}

#[test]
fn a_closed_pipe_does_not_abort_the_tasks() {
    let project = TestProject::new("[tasks.a]\ncommands = ['sleep 0.2; echo x; echo y', 'touch finished']");
    let mut child = project.command(&[]).spawn().unwrap();
    drop(child.stdout.take());
    assert!(child.wait().unwrap().success());
    assert!(project.exists("finished"));
}
