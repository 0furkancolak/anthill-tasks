//! `--graph`: writes the dependencies as a diagram that other tools can draw.
//!
//! Arrows lead from a task to those that wait for it, in the direction of the work.

use std::collections::BTreeMap;

use crate::config::Tasks;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramFormat {
    Mermaid,
    Dot,
}

/// Task names need no escaping, because they consist of harmless characters only.
pub fn draw(tasks: &Tasks, selected: &[&str], format: DiagramFormat) -> String {
    let lines = match format {
        DiagramFormat::Mermaid => mermaid_lines(tasks, selected),
        DiagramFormat::Dot => dot_lines(tasks, selected),
    };
    lines.join("\n")
}

/// Uses numbered nodes, because Mermaid gives words such as `end` a meaning of their own.
fn mermaid_lines(tasks: &Tasks, selected: &[&str]) -> Vec<String> {
    let ids: BTreeMap<&str, String> =
        selected.iter().enumerate().map(|(index, name)| (*name, format!("task{index}"))).collect();
    let nodes = selected.iter().map(|name| format!("    {}[\"{name}\"]", ids[name]));
    let arrows = arrows(tasks, selected).map(|(from, to)| format!("    {} --> {}", ids[from], ids[to]));
    ["flowchart LR".to_owned()].into_iter().chain(nodes).chain(arrows).collect()
}

fn dot_lines(tasks: &Tasks, selected: &[&str]) -> Vec<String> {
    let nodes = selected.iter().map(|name| format!("    \"{name}\";"));
    let arrows = arrows(tasks, selected).map(|(from, to)| format!("    \"{from}\" -> \"{to}\";"));
    let start = ["digraph tasks {".to_owned(), "    rankdir=LR;".to_owned()];
    start.into_iter().chain(nodes).chain(arrows).chain(["}".to_owned()]).collect()
}

/// Every selected task comes with its dependencies, so both ends of an arrow are selected.
fn arrows<'a>(tasks: &'a Tasks, selected: &'a [&str]) -> impl Iterator<Item = (&'a str, &'a str)> {
    selected
        .iter()
        .flat_map(|name| tasks[*name].dependencies.iter().map(move |dependency| (dependency.as_str(), *name)))
}
