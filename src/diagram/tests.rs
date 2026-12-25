use super::*;
use crate::config::Task;

fn tasks() -> Tasks {
    let group = |dependencies: &[&str]| Task {
        dependencies: dependencies.iter().map(|name| (*name).to_owned()).collect(),
        ..Task::default()
    };
    Tasks::from([("end".to_owned(), group(&[])), ("web:site".to_owned(), group(&["end"]))])
}

#[test]
fn mermaid_nodes_are_numbered_and_labelled() {
    let expected = "flowchart LR
    task0[\"end\"]
    task1[\"web:site\"]
    task0 --> task1";
    assert_eq!(draw(&tasks(), &["end", "web:site"], DiagramFormat::Mermaid), expected);
}

#[test]
fn dot_names_are_quoted() {
    let expected = "digraph tasks {
    rankdir=LR;
    \"end\";
    \"web:site\";
    \"end\" -> \"web:site\";
}";
    assert_eq!(draw(&tasks(), &["end", "web:site"], DiagramFormat::Dot), expected);
}
