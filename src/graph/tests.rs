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
fn orders_dependencies_first() {
    let tasks = tasks(&[("app", &["lib", "gen"]), ("lib", &["gen"]), ("gen", &[])]);
    assert_eq!(execution_order(&tasks, &[]).unwrap(), ["gen", "lib", "app"]);
}

#[test]
fn selects_only_the_target_and_its_upstream() {
    let tasks = tasks(&[("app", &["lib"]), ("lib", &[]), ("docs", &[])]);
    assert_eq!(execution_order(&tasks, &["app".into()]).unwrap(), ["lib", "app"]);
    assert!(execution_order(&tasks, &["nope".into()]).is_err());
}

#[test]
fn a_repeated_dependency_counts_once() {
    let tasks = tasks(&[("app", &["lib", "lib"]), ("lib", &[])]);
    assert_eq!(execution_order(&tasks, &[]).unwrap(), ["lib", "app"]);
}

#[test]
fn names_only_the_members_of_a_cycle() {
    let tasks = tasks(&[("a_outside", &["b"]), ("b", &["c"]), ("c", &["b"])]);
    assert_eq!(validate(&tasks).unwrap_err().to_string(), "dependency cycle: b -> c -> b");
}

#[test]
fn rejects_self_and_unknown_dependencies() {
    assert_eq!(validate(&tasks(&[("a", &["a"])])).unwrap_err().to_string(), "dependency cycle: a -> a");
    let unknown = validate(&tasks(&[("a", &["ghost"])])).unwrap_err().to_string();
    assert_eq!(unknown, "task 'a' depends on unknown task 'ghost'");
}
