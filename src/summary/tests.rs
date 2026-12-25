use super::*;
use crate::config::Task;

fn tasks(edges: &[(&str, &[&str])]) -> Tasks {
    let task = |dependencies: &[&str]| Task {
        dependencies: dependencies.iter().map(ToString::to_string).collect(),
        ..Task::default()
    };
    edges.iter().map(|(name, dependencies)| (name.to_string(), task(dependencies))).collect()
}

#[test]
fn the_critical_path_follows_the_slowest_dependencies() {
    let tasks = tasks(&[("fast", &[]), ("slow", &[]), ("skipped", &["slow"]), ("end", &["fast", "skipped"])]);
    let time = |task, seconds| TaskTime { task, seconds };
    let times = [time("fast", 1.0), time("slow", 2.0), time("end", 0.5)];
    let path = critical_path(&times, &["fast", "slow", "skipped", "end"], &tasks).unwrap();
    assert_eq!(path, CriticalPath { tasks: vec!["slow", "end"], seconds: 2.5 });
    assert_eq!(critical_path(&[], &["fast"], &tasks), None);
}
