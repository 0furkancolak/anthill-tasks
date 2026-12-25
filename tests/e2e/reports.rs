//! Machine readable events and the time summary.

use serde_json::Value;

use crate::common::{Run, TestProject};

const CHAIN: &str = r#"
[tasks.a]
commands = ["echo 'say \"hi\"'; sleep 0.2"]
[tasks.b]
deps = ["a"]
commands = ["sleep 0.1"]
[tasks.z]
commands = ["true"]
"#;

fn events(run: &Run) -> Vec<Value> {
    run.stdout.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

fn find<'a>(events: &'a [Value], kind: &str, task: &str) -> &'a Value {
    events.iter().find(|event| event["event"] == kind && event["task"] == task).unwrap()
}

#[test]
fn json_reports_every_step_as_one_object_per_line() {
    let project = TestProject::new(CHAIN);
    let run = project.run(&["--json"]).assert_code(0);
    let events = events(&run);
    assert_eq!(find(&events, "task_started", "a")["reasons"][0], "no successful run recorded");
    assert_eq!(find(&events, "output", "a")["line"], "say \"hi\"");
    assert!(find(&events, "task_finished", "a")["seconds"].as_f64().unwrap() >= 0.2);
    let last = events.last().unwrap();
    assert_eq!(last["event"], "run_finished");
    assert_eq!(last["ran"], 3);
    assert_eq!(last["critical_path"]["tasks"], serde_json::json!(["a", "b"]));
    assert_eq!(run.stderr, "");
}

#[test]
fn json_reports_failures_and_what_they_block() {
    let project = TestProject::new("[tasks.a]\ncommands = ['exit 3']\n[tasks.b]\ndeps = ['a']");
    let run = project.run(&["--json"]).assert_code(1);
    let events = events(&run);
    assert_eq!(find(&events, "task_failed", "a")["error"], "command 1 of 1 failed (exit status: 3)");
    let last = events.last().unwrap();
    assert_eq!(last["failed"], serde_json::json!(["a"]));
    assert_eq!(last["not_finished"], serde_json::json!([{"task": "b", "needs": ["a"]}]));
}

#[test]
fn json_covers_dry_runs_lists_and_bytes_that_are_not_text() {
    let project =
        TestProject::new("[tasks.a]\ndescription = 'First'\ncommands = ['printf \"\\\\377\\\\n\"']");
    let planned = events(&project.run(&["--json", "-n"]).assert_code(0));
    assert_eq!(find(&planned, "task_planned", "a")["verdict"], "run");
    let listed = events(&project.run(&["--json", "--list"]).assert_code(0));
    assert_eq!(find(&listed, "task_listed", "a")["description"], "First");
    let ran = events(&project.run(&["--json"]).assert_code(0));
    assert_eq!(find(&ran, "output", "a")["line"], "\u{fffd}");
}

#[test]
fn timings_show_the_chain_that_decides_the_total_time() {
    let project = TestProject::new(CHAIN);
    let run = project.run(&["--timings", "-j4"]).assert_code(0);
    let run = run.assert_stdout("timings:\n  a  0.2").assert_stdout("critical path: a -> b (0.3");
    assert!(!run.stdout.contains("times:"));
    let run = project.run(&["--timings"]).assert_code(0);
    assert!(!run.stdout.contains("critical path"), "nothing ran");
}
