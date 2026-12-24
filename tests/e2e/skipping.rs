//! Which tasks run, which are skipped, and whether a dry run predicts it.

use crate::common::TestProject;

/// `gen` drops comments, so its output can stay the same although its input changed.
const PIPELINE: &str = r#"
[tasks.gen]
inputs = ["schema.txt"]
outputs = ["gen.txt"]
commands = ["grep -v '^#' schema.txt > gen.txt"]

[tasks.build]
inputs = ["src/*.txt", "gen.txt"]
outputs = ["app.txt"]
deps = ["gen"]
commands = ["cat gen.txt src/*.txt > app.txt"]
"#;

fn built_pipeline() -> TestProject {
    let project = TestProject::new(PIPELINE);
    project.write("schema.txt", "schema\n");
    project.write("src/a.txt", "a\n");
    project.run(&[]).assert_code(0).assert_stdout("2 ran, 0 skipped");
    project
}

#[test]
fn builds_once_and_then_skips() {
    let project = built_pipeline();
    assert_eq!(project.read("app.txt"), "schema\na\n");
    project
        .run(&[])
        .assert_code(0)
        .assert_stdout("skip  build: up to date")
        .assert_stdout("0 ran, 2 skipped");
}

#[test]
fn touching_a_file_without_changing_it_is_not_a_change() {
    let project = built_pipeline();
    project.write("src/a.txt", "a\n");
    project.run(&[]).assert_stdout("0 ran, 2 skipped");
}

#[test]
fn runs_only_what_a_changed_input_affects() {
    let project = built_pipeline();
    project.write("src/a.txt", "b\n");
    let dry = project.run(&["--dry-run"]).assert_code(0);
    dry.assert_stdout("skip   gen    up to date").assert_stdout("run    build  input changed: src/a.txt");
    project.run(&[]).assert_stdout("run   build: input changed: src/a.txt").assert_stdout("1 ran, 1 skipped");
    assert_eq!(project.read("app.txt"), "schema\nb\n");
}

#[test]
fn notices_added_and_removed_inputs() {
    let project = built_pipeline();
    project.write("src/b.txt", "b\n");
    project.run(&[]).assert_stdout("input added: src/b.txt");
    project.remove("src/b.txt");
    project.run(&[]).assert_stdout("input removed: src/b.txt").assert_stdout("1 ran, 1 skipped");
}

#[test]
fn a_changed_dependency_reaches_its_dependents() {
    let project = built_pipeline();
    project.write("schema.txt", "# comment\nschema\n");
    project.run(&["-n"]).assert_stdout("run    build  dependency changed: gen");
    project.run(&[]).assert_stdout("run   build: dependency changed: gen").assert_stdout("2 ran");
}

#[test]
fn running_a_dependency_alone_still_updates_dependents_later() {
    let project = built_pipeline();
    project.write("schema.txt", "new\n");
    project.run(&["gen"]).assert_stdout("1 ran, 0 skipped");
    project.run(&["build"]).assert_stdout("1 ran, 1 skipped");
    assert_eq!(project.read("app.txt"), "new\na\n");
}

#[test]
fn a_recreated_identical_output_does_not_rebuild_dependents() {
    let project = built_pipeline();
    project.remove("gen.txt");
    let dry = project.run(&["-n"]).assert_stdout("run    gen    output missing: gen.txt");
    dry.assert_stdout("maybe  build  depends on the new outputs of: gen");
    project.run(&[]).assert_stdout("1 ran, 1 skipped");
}

#[test]
fn a_dependency_with_different_output_rebuilds_dependents() {
    let project = built_pipeline();
    project.write("gen.txt", "edited by hand\n");
    project.run(&["-n"]).assert_stdout("run    build  input changed: gen.txt");
    project.run(&[]).assert_stdout("1 ran, 1 skipped");
}

#[test]
fn a_changed_command_runs_the_task_again() {
    let project = built_pipeline();
    project.write("tasks.toml", &PIPELINE.replace("cat gen.txt", "cat -- gen.txt"));
    project.run(&[]).assert_stdout("run   build: commands changed").assert_stdout("1 ran, 1 skipped");
}

#[test]
fn a_dry_run_changes_nothing() {
    let project = TestProject::new(PIPELINE);
    project.write("schema.txt", "schema\n");
    let dry = project.run(&["--dry-run"]).assert_code(0);
    dry.assert_stdout("run    gen    no successful run recorded");
    assert!(!project.exists("gen.txt"));
    assert!(!project.exists(".anthill-tasks"));
}

#[test]
fn works_from_another_directory() {
    let project = built_pipeline();
    let file = project.path("tasks.toml");
    let output = project.command(&["-f", file.to_str().unwrap()]).current_dir("/").output().unwrap();
    crate::common::Run::from(output).assert_code(0).assert_stdout("0 ran, 2 skipped");
}
