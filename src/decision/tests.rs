use super::*;
use crate::snapshot::TaskResult;

fn snapshot() -> Snapshot {
    let result = TaskResult { fingerprint: "f".into(), outputs: Some("o".into()) };
    Snapshot {
        commands: "c".into(),
        inputs: [("a.txt".into(), "1".into()), ("gen/b.txt".into(), "1".into())].into(),
        dependencies: [("gen".into(), result)].into(),
        environment: [("HOME".into(), "1".into())].into(),
        variables: [("mode".into(), "1".into())].into(),
    }
}

fn decide_change(change: impl FnOnce(&mut Snapshot)) -> Decision {
    let mut current = snapshot();
    change(&mut current);
    decide(&current, Some(&snapshot()), vec![], &["gen".into()])
}

#[test]
fn skips_only_an_identical_snapshot() {
    assert_eq!(decide_change(|_| ()), Decision::Skip);
    assert_eq!(decide(&snapshot(), None, vec![], &[]), Decision::Run(vec![Reason::NoRecord]));
}

#[test]
fn names_every_kind_of_change() {
    let run = |reason| Decision::Run(vec![reason]);
    assert_eq!(decide_change(|now| now.variables.clear()), run(Reason::VariableChanged("mode".into())));
    assert_eq!(decide_change(|now| now.environment.clear()), run(Reason::EnvironmentChanged("HOME".into())));
    assert_eq!(decide_change(|now| now.commands = "x".into()), run(Reason::CommandsChanged));
    assert_eq!(
        decide_change(|now| *now.inputs.get_mut("a.txt").unwrap() = "2".into()),
        run(Reason::InputChanged("a.txt".into()))
    );
    assert_eq!(
        decide_change(|now| drop(now.inputs.insert("z".into(), "1".into()))),
        run(Reason::InputAdded("z".into()))
    );
    assert_eq!(
        decide_change(|now| drop(now.inputs.remove("a.txt"))),
        run(Reason::InputRemoved("a.txt".into()))
    );
    assert_eq!(decide_change(|now| now.dependencies.clear()), run(Reason::DependencyRemoved("gen".into())));
    assert_eq!(
        decide_change(|now| now.dependencies.get_mut("gen").unwrap().fingerprint = "x".into()),
        run(Reason::DependencyChanged("gen".into()))
    );
    assert_eq!(
        decide_change(|now| now.dependencies.get_mut("gen").unwrap().outputs = Some("x".into())),
        run(Reason::DependencyOutputsChanged("gen".into()))
    );
}

#[test]
fn an_unknown_dependency_result_leaves_the_task_undecided() {
    let decision = decide_change(|now| {
        now.dependencies.get_mut("gen").unwrap().outputs = None;
        now.inputs.remove("gen/b.txt");
    });
    assert_eq!(decision, Decision::Undecided(vec!["gen".into()]));
}

#[test]
fn long_explanations_are_shortened() {
    let reasons: Vec<Reason> = ["a", "b", "c", "d", "e"].map(|name| Reason::InputAdded(name.into())).into();
    assert_eq!(describe(&reasons), "input added: a; input added: b; input added: c; and 2 more");
}
