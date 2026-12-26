//! Outputs of earlier runs that come back without running the commands.

use std::fs;
use std::thread;
use std::time::Duration;

use crate::common::TestProject;

/// Links are not cached on Windows.
const CREATE_LINK: &str = if cfg!(windows) { "true" } else { "ln -sfn data out/link" };
const CACHED: &str = r#"
[output_cache]
max_mb = 1
[tasks.build]
inputs = ["in"]
outputs = ["out"]
commands = ["echo ran >> log", "mkdir -p out/bin; cat in > out/data; cp in out/bin/tool; chmod 755 out/bin/tool; CREATE_LINK"]
[tasks.use]
deps = ["build"]
inputs = ["out/**"]
commands = ["true"]
"#;

fn log_lines(project: &TestProject) -> usize {
    project.read("log").lines().count()
}

fn cached_tasks() -> String {
    CACHED.replace("CREATE_LINK", CREATE_LINK)
}

fn built_twice() -> TestProject {
    let project = TestProject::new(&cached_tasks());
    for contents in ["one\n", "two\n"] {
        project.write("in", contents);
        project.run(&["build"]).assert_code(0).assert_stdout("1 ran");
    }
    project
}

#[test]
fn returning_to_an_earlier_input_restores_its_outputs() {
    let project = built_twice();
    project.write("in", "one\n");
    project.run(&["-n", "build"]).assert_stdout("cache  build  input changed: in (outputs are in the cache)");
    let run = project.run(&["build"]).assert_code(0).assert_stdout("cache build: input changed: in");
    run.assert_stdout("0 ran, 0 skipped, 1 restored");
    assert_eq!(log_lines(&project), 2);
    assert_eq!(project.read("out/data"), "one\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        assert_eq!(fs::read_link(project.path("out/link")).unwrap().to_str(), Some("data"));
        let mode = fs::metadata(project.path("out/bin/tool")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }
    project.run(&["build"]).assert_stdout("0 ran, 1 skipped");
}

/// Otherwise a tool that compares dates, such as `make`, would take restored files for old ones.
#[test]
fn restored_outputs_are_newer_than_the_inputs() {
    let project = built_twice();
    project.write("in", "one\n");
    project.run(&["build"]).assert_code(0).assert_stdout("1 restored");
    let modified = |path| fs::metadata(project.path(path)).unwrap().modified().unwrap();
    assert!(modified("out/data") >= modified("in"));
}

#[test]
fn deleted_outputs_come_back() {
    let project = built_twice();
    fs::remove_dir_all(project.path("out")).unwrap();
    project.run(&[]).assert_code(0).assert_stdout("1 restored");
    assert_eq!(project.read("out/data"), "two\n");
    assert_eq!(log_lines(&project), 2);
}

#[test]
fn never_deletes_or_hides_files_that_it_does_not_know() {
    let project = built_twice();
    project.write("out/mine", "precious");
    project.write("in", "one\n");
    project.run(&["-n", "build"]).assert_stdout("run    build");
    project.run(&["build"]).assert_code(0).assert_stdout("1 ran");
    assert_eq!(project.read("out/mine"), "precious");
}

#[cfg(unix)]
#[test]
fn does_not_write_through_a_link_that_replaced_an_output() {
    let project = built_twice();
    fs::remove_dir_all(project.path("out")).unwrap();
    project.write("elsewhere/data", "keep");
    std::os::unix::fs::symlink("elsewhere", project.path("out")).unwrap();
    project.write("in", "one\n");
    project.run(&["-n", "build"]).assert_stdout("run    build");
}

#[test]
fn damaged_entries_are_built_again() {
    let project = built_twice();
    for object in fs::read_dir(project.path(".anthill-tasks/outputs/objects")).unwrap() {
        fs::write(object.unwrap().path(), "damaged").unwrap();
    }
    project.write("in", "one\n");
    let run = project.run(&["build"]).assert_code(0).assert_stdout("1 ran");
    run.assert_stderr("warning: cannot restore the outputs of 'build'");
    assert_eq!(project.read("out/data"), "one\n");
}

#[test]
fn stays_within_its_size_and_drops_the_oldest_entry() {
    let project = TestProject::new(
        "[output_cache]\nmax_mb = 1\n[tasks.a]\ninputs = ['in']\noutputs = ['out']\ncommands = ['head -c 400000 /dev/zero | tr \"\\\\0\" \"$(cat in)\" > out']",
    );
    for contents in ["1", "2", "3"] {
        project.write("in", contents);
        project.run(&[]).assert_code(0).assert_stdout("1 ran");
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(fs::read_dir(project.path(".anthill-tasks/outputs/objects")).unwrap().count(), 2);
    project.write("in", "2");
    project.run(&[]).assert_stdout("1 restored");
    project.write("in", "1");
    project.run(&[]).assert_stdout("1 ran");
}

#[test]
fn forced_always_and_excluded_tasks_really_run() {
    let project = built_twice();
    project.run(&["--force", "build"]).assert_stdout("1 ran");
    for setting in ["always = true", "cache = false"] {
        project.write(
            "tasks.toml",
            &cached_tasks().replace("[tasks.build]", &format!("[tasks.build]\n{setting}")),
        );
        for contents in ["three", "four", "three", "four"] {
            project.write("in", contents);
            project.run(&["build"]).assert_code(0).assert_stdout("1 ran");
        }
    }
}

#[test]
fn nothing_is_stored_unless_asked() {
    let project = TestProject::new(&cached_tasks().replace("[output_cache]\nmax_mb = 1\n", ""));
    project.write("in", "x");
    project.run(&[]).assert_code(0);
    assert!(!project.exists(".anthill-tasks/outputs"));
}
