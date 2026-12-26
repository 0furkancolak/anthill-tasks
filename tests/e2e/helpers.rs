//! `--init` and `--graph`.

use crate::common::TestProject;

#[test]
fn the_sample_file_works_as_it_is() {
    let project = TestProject::new("");
    project.remove("tasks.toml");
    project.run(&["--init"]).assert_code(0).assert_stdout("created tasks.toml");
    project.run(&[]).assert_code(0).assert_stdout("[show] Hello, world");
    // On Windows a quote in a value is refused.
    let name = if cfg!(windows) { "$(id) x" } else { "$(id) \"x\"" };
    let run = project.run(&["show", "--set", &format!("name={name}")]).assert_code(0);
    run.assert_stdout(&format!("[show] Hello, {name}"));
}

#[test]
fn init_never_replaces_a_file() {
    let project = TestProject::new("mine");
    project.run(&["--init"]).assert_code(2).assert_stderr("tasks.toml already exists");
    assert_eq!(project.read("tasks.toml"), "mine");
    project.run(&["--init", "other.toml"]).assert_code(2).assert_stderr("use --file");
    project.run(&["--init", "-f", "other.toml"]).assert_code(0);
    assert!(project.exists("other.toml"));
}

#[test]
fn graph_shows_the_named_tasks_with_their_dependencies() {
    let project = TestProject::new(
        "[tasks.a]\ncommands = ['true']\n[tasks.b]\ndeps = ['a']\n[tasks.c]\ncommands = ['true']",
    );
    let run = project.run(&["--graph", "mermaid", "b"]).assert_code(0);
    assert_eq!(run.stdout, "flowchart LR\n    task0[\"a\"]\n    task1[\"b\"]\n    task0 --> task1\n");
    let run = project.run(&["--graph=dot"]).assert_code(0);
    run.assert_stdout("\"a\" -> \"b\";").assert_stdout("\"c\";");
    project.run(&["--graph=dot", "nope"]).assert_code(2).assert_stderr("unknown task 'nope'");
}
