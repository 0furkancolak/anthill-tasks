//! Remembered hashes save time and must never hide a change.

use std::thread;
use std::time::Duration;

use crate::common::TestProject;

const COPY: &str = "[tasks.a]\ninputs = ['in']\noutputs = ['out']\ncommands = ['cat in > out']";
const CACHE: &str = ".anthill-tasks/hashes";
/// Files younger than this are not remembered.
const SETTLING_TIME: Duration = Duration::from_millis(3100);

#[test]
fn quick_changes_of_the_same_size_are_never_missed() {
    let project = TestProject::new(COPY);
    for round in 0..50 {
        let contents = format!("{round:03}\n");
        project.write("in", &contents);
        project.run(&[]).assert_code(0).assert_stdout("1 ran, 0 skipped");
        assert_eq!(project.read("out"), contents);
    }
}

#[test]
fn remembers_settled_files_and_still_notices_their_next_change() {
    let project = TestProject::new(COPY);
    project.write("in", "1\n");
    project.run(&[]).assert_stdout("1 ran");
    thread::sleep(SETTLING_TIME);
    project.run(&["-n"]).assert_stdout("up to date");
    assert!(!project.exists(CACHE), "a dry run must not write");
    project.run(&["--no-cache"]).assert_stdout("1 skipped");
    assert!(!project.exists(CACHE), "--no-cache must not write");
    project.run(&[]).assert_stdout("1 skipped");
    assert_eq!(project.read(CACHE).lines().count(), 3, "a header, the input and the output");

    project.write("in", "2\n");
    project.run(&["-n"]).assert_stdout("input changed: in");
    project.run(&[]).assert_stdout("input changed: in");
    assert_eq!(project.read("out"), "2\n");
}
