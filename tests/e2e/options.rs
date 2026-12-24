//! Options that change which tasks run and how the run ends.

use crate::common::TestProject;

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
