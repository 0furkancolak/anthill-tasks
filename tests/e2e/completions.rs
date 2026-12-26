//! Runs the bash completion script. Zsh and fish are not present on every machine.

use std::iter;
use std::path::Path;
use std::process::Command;

use crate::common::TestProject;

/// On Windows plain `bash` is the program that starts Linux.
const BASH: &str = if cfg!(windows) { r"C:\Program Files\Git\bin\bash.exe" } else { "bash" };
const TASKS: &str = "[include]\nweb = 'web/tasks.toml'\n[tasks.build]\ncommands = ['true']";

fn project() -> TestProject {
    let project = TestProject::new(TASKS);
    project.write("web/tasks.toml", "[tasks.site]\ncommands = ['true']");
    let script = project.run(&["--completions", "bash"]).assert_code(0).stdout;
    project.write("completion.bash", &script);
    project
}

/// `words` are what bash makes of the line. The cursor is at the end of the last one.
fn complete(project: &TestProject, line: &str, words: &str) -> String {
    let script = format!(
        "source ./completion.bash; COMP_LINE='{line}'; COMP_POINT=${{#COMP_LINE}}; COMP_WORDS=({words}); \
         COMP_CWORD=$((${{#COMP_WORDS[@]}} - 1)); _anthill_tasks; echo \"${{COMPREPLY[*]}}\""
    );
    let programs = Path::new(env!("CARGO_BIN_EXE_anthill-tasks")).parent().unwrap().to_owned();
    let inherited = std::env::var_os("PATH").unwrap();
    let search_path = std::env::join_paths(iter::once(programs).chain(std::env::split_paths(&inherited)));
    let mut command = Command::new(BASH);
    command.args(["--norc", "-c", &script]).current_dir(project.path("")).env("PATH", search_path.unwrap());
    let output = command.output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn bash_completes_tasks_and_options() {
    let project = project();
    assert_eq!(complete(&project, "anthill-tasks ", "anthill-tasks ''"), "build web:site");
    assert_eq!(complete(&project, "anthill-tasks b", "anthill-tasks b"), "build");
    assert_eq!(complete(&project, "anthill-tasks --dr", "anthill-tasks --dr"), "--dry-run");
    assert_eq!(complete(&project, "anthill-tasks --graph m", "anthill-tasks --graph m"), "mermaid");
}

#[test]
fn bash_completes_the_part_after_a_colon() {
    let project = project();
    assert_eq!(complete(&project, "anthill-tasks web:s", "anthill-tasks web : s"), "site");
    assert_eq!(
        complete(&project, "anthill-tasks -f web/tasks.toml ", "anthill-tasks -f web/tasks.toml ''"),
        "site"
    );
}

/// Bash 3.2 leaves the option in one word, newer versions split it at `=`.
#[test]
fn bash_reads_the_file_name_after_an_equals_sign() {
    let project = project();
    let line = "anthill-tasks --file=web/tasks.toml ";
    assert_eq!(complete(&project, line, "anthill-tasks --file=web/tasks.toml ''"), "site");
    assert_eq!(complete(&project, line, "anthill-tasks --file = web/tasks.toml ''"), "site");
}
