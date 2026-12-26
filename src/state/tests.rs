use super::*;
use crate::test_dir::TestDir;

fn record() -> Record {
    let snapshot = Snapshot {
        commands: "c".into(),
        inputs: [("dir/odd \"name\".txt".into(), "1".into())].into(),
        dependencies: BTreeMap::new(),
        environment: BTreeMap::new(),
        variables: BTreeMap::new(),
    };
    Record { outputs: Some("o".into()), snapshot }
}

#[test]
fn records_survive_a_reload_until_forgotten() {
    let dir = TestDir::new();
    let _lock = StateLock::acquire(dir.path()).unwrap();
    let mut state = State::load(dir.path()).unwrap();
    state.record("build", record()).unwrap();
    assert_eq!(State::load(dir.path()).unwrap().get("build"), Some(&record()));

    state.forget("build").unwrap();
    assert_eq!(State::load(dir.path()).unwrap().get("build"), None);
}

#[test]
fn damaged_or_foreign_records_are_ignored() {
    let dir = TestDir::new();
    for contents in ["not toml [", "version = 999\n[tasks]\n"] {
        dir.write(".anthill-tasks/state.toml", contents);
        assert!(State::load(dir.path()).unwrap().records.tasks.is_empty(), "{contents}");
    }
}

#[test]
fn only_one_run_can_hold_the_lock() {
    let dir = TestDir::new();
    let lock = StateLock::acquire(dir.path()).unwrap();
    assert!(StateLock::acquire(dir.path()).is_err());
    drop(lock);
    assert!(StateLock::acquire(dir.path()).is_ok());
}

#[test]
fn the_state_directory_hides_itself_from_git_and_file_watchers() {
    let dir = TestDir::new();
    let ignore_file = dir.path().join(STATE_DIR).join(".gitignore");
    drop(StateLock::acquire(dir.path()).unwrap());
    assert_eq!(fs::read_to_string(&ignore_file).unwrap(), "*\n");

    fs::write(&ignore_file, "edited by the user\n").unwrap();
    drop(StateLock::acquire(dir.path()).unwrap());
    assert_eq!(fs::read_to_string(&ignore_file).unwrap(), "edited by the user\n");
}

#[cfg(unix)]
#[test]
fn only_the_owner_can_read_the_records() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TestDir::new();
    let _lock = StateLock::acquire(dir.path()).unwrap();
    State::load(dir.path()).unwrap().record("build", record()).unwrap();
    let metadata = fs::metadata(dir.path().join(STATE_DIR).join(STATE_FILE)).unwrap();
    assert_eq!(metadata.permissions().mode() & 0o077, 0);
}
