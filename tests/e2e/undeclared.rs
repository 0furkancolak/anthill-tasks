//! Warnings about tasks that read the output of another task without naming it in `deps`.

use crate::common::TestProject;

const WARNING: &str = "warning: task 'use' reads outputs of 'make' but does not list it in deps\n";

fn project(input: &str, dependencies: &str) -> TestProject {
    TestProject::new(&format!(
        r#"
        [tasks.make]
        outputs = ["out/dir"]
        commands = ["mkdir -p out/dir/deep; echo x > out/dir/deep/file.txt"]
        [tasks.between]
        deps = ["make"]
        [tasks.use]
        inputs = ["{input}"]
        deps = [{dependencies}]
        commands = ["true"]
        "#
    ))
}

#[test]
fn warns_even_if_the_input_does_not_exist_yet() {
    for input in ["out/dir/deep/file.txt", "out", "out/dir/**/*.txt"] {
        let run = project(input, "").run(&["-n", "make", "use"]);
        assert_eq!(run.stderr, WARNING, "{input}");
    }
}

#[test]
fn warns_about_files_that_a_wide_pattern_finds_inside_an_output() {
    let project = project("**/*.txt", "");
    project.run(&["make"]).assert_code(0);
    assert_eq!(project.run(&["-n"]).assert_code(0).stderr, WARNING);
    assert_eq!(project.run(&[]).assert_code(0).stderr, WARNING);
    // Also when the producer is not part of the run or would run first.
    assert_eq!(project.run(&["use"]).assert_code(0).stderr, WARNING);
    assert_eq!(project.run(&["-n", "--force"]).assert_code(0).stderr, WARNING);
}

#[test]
fn direct_and_indirect_dependencies_are_fine() {
    for dependencies in ["\"make\"", "\"between\""] {
        let project = project("out/dir/**/*.txt", dependencies);
        assert_eq!(project.run(&["-n"]).assert_code(0).stderr, "");
        assert_eq!(project.run(&[]).assert_code(0).stderr, "");
        assert_eq!(project.run(&[]).assert_code(0).stderr, "");
    }
}

#[test]
fn unrelated_paths_cause_no_warning() {
    // Wildcards that match only the output directory itself do not read anything from it.
    for input in ["out/directory/*.txt", "out/*", "*"] {
        let project = project(input, "");
        for _ in 0..2 {
            assert_eq!(project.run(&[]).assert_code(0).stderr, "", "{input}");
        }
    }
}
