//! Options that change which tasks run and how the run ends.

use crate::common::{Run, TestProject};

const CHAIN: &str = r#"
[tasks.gen]
outputs = ["gen.txt"]
commands = ["echo gen >> log", "echo same > gen.txt"]
[tasks.build]
deps = ["gen"]
commands = ["echo build >> log"]
"#;

#[test]
fn force_without_names_runs_everything() {
    let project = TestProject::new(CHAIN);
    project.run(&[]).assert_code(0);
    let dry = project.run(&["--force", "-n"]).assert_stdout("run    gen    forced");
    dry.assert_stdout("run    build  forced");
    project.run(&["--force"]).assert_code(0).assert_stdout("2 ran, 0 skipped");
    project.run(&[]).assert_stdout("0 ran, 2 skipped");
}

#[test]
fn force_with_a_name_leaves_its_dependencies_alone() {
    let project = TestProject::new(CHAIN);
    project.run(&[]).assert_code(0);
    project.run(&["--force", "build"]).assert_stdout("run   build: forced").assert_stdout("1 ran, 1 skipped");
    assert_eq!(project.read("log"), "gen\nbuild\nbuild\n");
}

#[test]
fn an_always_task_runs_every_time_but_its_dependents_need_a_reason() {
    let project = TestProject::new(&CHAIN.replace("[tasks.gen]", "[tasks.gen]\nalways = true"));
    project.run(&[]).assert_stdout("2 ran, 0 skipped");
    let dry = project.run(&["-n"]).assert_stdout("run    gen    always runs");
    dry.assert_stdout("maybe  build  depends on the new outputs of: gen");
    project.run(&[]).assert_stdout("run   gen: always runs").assert_stdout("1 ran, 1 skipped");
}

const WITH_ENV: &str = "[tasks.a]\nenv = ['TARGET_URL']\ncommands = ['true']";

fn run_with_url(project: &TestProject, url: Option<&str>) -> Run {
    let mut command = project.command(&[]);
    match url {
        Some(url) => command.env("TARGET_URL", url),
        None => command.env_remove("TARGET_URL"),
    };
    command.output().unwrap().into()
}

#[test]
fn a_changed_environment_variable_runs_the_task_again() {
    let project = TestProject::new(WITH_ENV);
    for url in [None, Some(""), Some("one"), Some("two")] {
        run_with_url(&project, url).assert_code(0).assert_stdout("1 ran");
        run_with_url(&project, url).assert_code(0).assert_stdout("1 skipped");
    }
    run_with_url(&project, None).assert_stdout("run   a: environment variable changed: TARGET_URL");
}

#[test]
fn values_of_environment_variables_are_never_shown_or_stored() {
    let project = TestProject::new(WITH_ENV);
    for value in ["hunter2-first", "hunter2-second"] {
        let run = run_with_url(&project, Some(value)).assert_code(0);
        assert!(!run.stdout.contains("hunter2") && !run.stderr.contains("hunter2"));
        assert!(!project.read(".anthill-tasks/state.toml").contains("hunter2"));
    }
}

#[test]
fn an_environment_change_reaches_the_dependents() {
    let project = TestProject::new(&format!("{WITH_ENV}\n[tasks.b]\ndeps = ['a']\ncommands = ['true']"));
    run_with_url(&project, Some("one")).assert_code(0);
    run_with_url(&project, Some("two")).assert_stdout("run   b: dependency changed: a");
}

/// Written by the first released format, before `env` existed.
const OLD_RECORD: &str = r#"
version = 1
[tasks.a]
commands = "COMMANDS"
[tasks.a.inputs]
[tasks.a.dependencies]
"#;

#[test]
fn records_of_older_versions_stay_valid() {
    let project = TestProject::new("[tasks.a]\ncommands = ['true']");
    // SHA-256 of the length 4 as eight little-endian bytes, followed by "true".
    let commands = "46d058fc4ef77f3fd874fde10d5335b24dbbb60eb4f66d45d732ab1c5b0d7250";
    project.write(".anthill-tasks/state.toml", &OLD_RECORD.replace("COMMANDS", commands));
    let run = project.run(&[]).assert_code(0).assert_stdout("1 skipped");
    assert_eq!(run.stderr, "");
}

const DESCRIBED: &str = r#"
[tasks.site]
description = "Joins the pages"
deps = ["header", "body"]
[tasks.header]
description = "Builds the title"
commands = ["true"]
[tasks.body]
commands = ["true"]
"#;

#[test]
fn list_shows_descriptions_and_dependencies_without_running() {
    let project = TestProject::new(DESCRIBED);
    let run = project.run(&["--list"]).assert_code(0);
    assert_eq!(run.stdout, "body\nheader  Builds the title\nsite    Joins the pages (needs header, body)\n");
    assert!(!project.exists(".anthill-tasks"));
    let run = project.run(&["-l", "header"]).assert_code(0);
    assert_eq!(run.stdout, "header  Builds the title\n");
}

#[test]
fn a_mistyped_name_gets_a_suggestion() {
    let project = TestProject::new(DESCRIBED);
    project.run(&["haeder"]).assert_code(2).assert_stderr("unknown task 'haeder', did you mean 'header'?");
    let run = project.run(&["deploy"]).assert_code(2).assert_stderr("unknown task 'deploy'");
    assert!(!run.stderr.contains("did you mean"));
    project.write("tasks.toml", &DESCRIBED.replace("\"body\"]", "\"bdy\"]"));
    project.run(&[]).assert_code(2).assert_stderr("depends on unknown task 'bdy', did you mean 'body'?");
}
