//! Variables, included files and tasks in subdirectories.

use crate::common::TestProject;

const WITH_VARIABLE: &str = r#"
[vars]
mode = "debug"
[tasks.build]
vars = ["mode"]
commands = ['printf "%s\n" "$mode" > built']
[tasks.other]
commands = ['echo "${mode-unset}" > other']
"#;

#[test]
fn a_variable_has_a_default_and_can_be_set() {
    let project = TestProject::new(WITH_VARIABLE);
    project.run(&[]).assert_code(0);
    assert_eq!(project.read("built"), "debug\n");
    project.run(&["--set", "mode=release"]).assert_stdout("run   build: variable changed: mode");
    assert_eq!(project.read("built"), "release\n");
    project.run(&["--set=mode=release"]).assert_stdout("0 ran, 2 skipped");
}

/// `cmd` cannot be stopped from reading such a value as code, see `cmd_tasks.rs`.
#[cfg(unix)]
#[test]
fn values_are_never_executed_as_shell_code() {
    let project = TestProject::new(WITH_VARIABLE);
    let hostile = "x'; touch hacked; $(touch hacked) `touch hacked` \" && touch hacked #=";
    project.run(&["--set", &format!("mode={hostile}")]).assert_code(0);
    assert_eq!(project.read("built"), format!("{hostile}\n"));
    assert!(!project.exists("hacked"));
}

#[test]
fn a_task_does_not_see_variables_that_it_does_not_list() {
    let project = TestProject::new(WITH_VARIABLE);
    let output = project.command(&["other", "--set", "mode=x"]).env("mode", "from outside").output().unwrap();
    assert!(output.status.success());
    assert_eq!(project.read("other"), "unset\n");
}

#[test]
fn rejects_unknown_and_malformed_settings() {
    let project = TestProject::new(WITH_VARIABLE);
    project
        .run(&["--set", "mod=x"])
        .assert_code(2)
        .assert_stderr("unknown variable 'mod', did you mean 'mode'?");
    project.run(&["--set", "mode"]).assert_code(2).assert_stderr("--set needs NAME=VALUE");
}

fn monorepo() -> TestProject {
    let project = TestProject::new(
        r#"
        [vars]
        mode = "outer"
        [include]
        web = "apps/web/tasks.toml"
        [tasks.all]
        deps = ["web:bundle"]
        inputs = ["apps/web/dist/**"]
        commands = ["cat apps/web/dist/app > all"]
        "#,
    );
    project.write(
        "apps/web/tasks.toml",
        r#"
        [vars]
        mode = "inner"
        [include]
        icons = "icons/icons.toml"
        [tasks.prepare]
        commands = ["true"]
        [tasks.bundle]
        deps = ["prepare", "icons:draw"]
        inputs = ["src/*.js"]
        outputs = ["dist"]
        vars = ["mode"]
        commands = ['mkdir -p dist; cat src/*.js > dist/app; echo "$mode" >> dist/app']
        "#,
    );
    project
        .write("apps/web/icons/icons.toml", "[tasks.draw]\noutputs = ['icon']\ncommands = ['echo i > icon']");
    project.write("apps/web/src/a.js", "code\n");
    project
}

#[test]
fn included_tasks_run_in_their_own_directory() {
    let project = monorepo();
    project.run(&["all"]).assert_code(0).assert_stdout("4 ran");
    assert_eq!(project.read("all"), "code\nouter\n");
    assert_eq!(project.read("apps/web/icons/icon"), "i\n");
    project.run(&["all"]).assert_stdout("0 ran, 4 skipped");
    project.write("apps/web/src/a.js", "new\n");
    project
        .run(&["-n"])
        .assert_stdout("input changed: apps/web/src/a.js")
        .assert_stdout("skip   web:icons:draw");
}

#[test]
fn an_included_file_still_works_on_its_own() {
    let project = monorepo();
    let file = project.path("apps/web/tasks.toml");
    project.run(&["-f", file.to_str().unwrap(), "bundle"]).assert_code(0).assert_stdout("3 ran");
    assert_eq!(project.read("apps/web/dist/app"), "code\ninner\n");
    // Its records must not count as inputs of the outer project.
    project.write("tasks.toml", "[tasks.a]\ninputs = ['apps']\ncommands = ['true']");
    project.run(&[]).assert_code(0);
    project.run(&["-f", file.to_str().unwrap(), "--force"]).assert_code(0);
    project.run(&[]).assert_stdout("1 skipped");
}

#[test]
fn errors_name_the_included_file() {
    let project = monorepo();
    project.write("apps/web/icons/icons.toml", "[tasks.draw]\nnope = 1");
    project
        .run(&[])
        .assert_code(2)
        .assert_stderr("apps/web/icons/icons.toml: ")
        .assert_stderr("unknown field");
    project.write("tasks.toml", "[include]\nweb = 'missing.toml'");
    project.run(&[]).assert_code(2).assert_stderr("cannot read").assert_stderr("missing.toml");
    project.write("tasks.toml", "[include]\nweb = '../tasks.toml'");
    project.run(&[]).assert_code(2).assert_stderr("must stay inside the project directory");
    project.write("tasks.toml", "[include]\nweb = 'tasks.toml'");
    project.run(&[]).assert_code(2).assert_stderr("includes itself");
}
