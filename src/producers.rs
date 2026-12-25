//! Finds tasks whose outputs are read without a dependency on them. The reader might then start
//! too early, so its result would depend on chance.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use crate::config::{Task, Tasks};
use crate::report::Reporter;
use crate::{files, graph};

/// `input_files` are the existing files that the input patterns match.
pub fn warn_about_undeclared<'a>(
    tasks: &Tasks,
    name: &str,
    task: &Task,
    input_files: impl Iterator<Item = &'a String>,
    reporter: &Reporter,
) {
    let owners = undeclared_outputs(tasks, name);
    let mut producers = BTreeSet::new();
    for (output, producer) in &owners {
        if task.inputs.iter().any(|pattern| files::reads_from(pattern, output)) {
            producers.insert(*producer);
        }
    }
    producers.extend(input_files.filter_map(|file| producer_of(&owners, file)));
    for producer in producers {
        reporter.warn(format!("task '{name}' reads outputs of '{producer}' but does not list it in deps"));
    }
}

/// Maps the outputs of every task that is not certain to finish before this one to their task.
fn undeclared_outputs<'a>(tasks: &'a Tasks, name: &str) -> BTreeMap<&'a str, &'a str> {
    let upstream = graph::upstream(tasks, name);
    tasks
        .iter()
        .filter(|(other, _)| *other != name && !upstream.contains(other.as_str()))
        .flat_map(|(other, task)| task.outputs.iter().map(move |output| (output.as_str(), other.as_str())))
        .collect()
}

/// Looks up the file and each of its parent directories.
fn producer_of<'a>(owners: &BTreeMap<&str, &'a str>, file: &str) -> Option<&'a str> {
    let mut paths = iter::successors(Some(file), |path| path.rsplit_once('/').map(|(parent, _)| parent));
    paths.find_map(|path| owners.get(path).copied())
}
