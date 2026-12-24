use super::*;
use crate::test_dir::TestDir;

fn snapshot() -> Snapshot {
    Snapshot {
        commands: "c".into(),
        inputs: [("dir/odd \"name\".txt".into(), "1".into())].into(),
        dependencies: BTreeMap::new(),
    }
}

#[test]
fn records_survive_a_reload_until_forgotten() {
    let dir = TestDir::new();
    let _lock = StateLock::acquire(dir.path()).unwrap();
    let mut state = State::load(dir.path()).unwrap();
    state.record("build", snapshot()).unwrap();
    assert_eq!(State::load(dir.path()).unwrap().get("build"), Some(&snapshot()));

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
