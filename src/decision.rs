//! Decides whether a task has to run and explains why. Shared by real and dry runs.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::files::Digest;
use crate::snapshot::{Snapshot, is_covered};

#[cfg(test)]
mod tests;

const MAX_SHOWN_REASONS: usize = 3;

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Skip,
    Run(Vec<Reason>),
    /// Only in a dry run: depends on what these dependencies produce.
    Undecided(Vec<String>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Reason {
    NoRecord,
    Forced,
    AlwaysRuns,
    CommandsChanged,
    EnvironmentChanged(String),
    VariableChanged(String),
    OutputMissing(String),
    OutputsChanged,
    OutputsNotRecorded,
    InputAdded(String),
    InputChanged(String),
    InputRemoved(String),
    DependencyAdded(String),
    DependencyChanged(String),
    DependencyOutputsChanged(String),
    DependencyRemoved(String),
}

pub fn decide(
    current: &Snapshot,
    recorded: Option<&Snapshot>,
    standing_reasons: Vec<Reason>,
    pending_outputs: &[String],
) -> Decision {
    let Some(recorded) = recorded else {
        return Decision::Run(vec![Reason::NoRecord]);
    };
    let mut reasons = standing_reasons;
    if current.commands != recorded.commands {
        reasons.push(Reason::CommandsChanged);
    }
    let environment = changed_names(&current.environment, &recorded.environment);
    reasons.extend(environment.into_iter().map(Reason::EnvironmentChanged));
    let variables = changed_names(&current.variables, &recorded.variables);
    reasons.extend(variables.into_iter().map(Reason::VariableChanged));
    reasons.extend(input_changes(current, recorded, pending_outputs));
    reasons.extend(dependency_changes(current, recorded));
    if !reasons.is_empty() {
        return Decision::Run(reasons);
    }
    match unfinished_dependencies(current) {
        unfinished if unfinished.is_empty() => Decision::Skip,
        unfinished => Decision::Undecided(unfinished),
    }
}

/// A name that was added to or removed from the list also counts as changed.
fn changed_names(current: &BTreeMap<String, Digest>, recorded: &BTreeMap<String, Digest>) -> Vec<String> {
    let names: BTreeSet<&String> = current.keys().chain(recorded.keys()).collect();
    names.into_iter().filter(|name| current.get(*name) != recorded.get(*name)).cloned().collect()
}

fn input_changes(current: &Snapshot, recorded: &Snapshot, pending_outputs: &[String]) -> Vec<Reason> {
    let mut changes = Vec::new();
    for (path, digest) in &current.inputs {
        match recorded.inputs.get(path) {
            None => changes.push(Reason::InputAdded(path.clone())),
            Some(old) if old != digest => changes.push(Reason::InputChanged(path.clone())),
            Some(_) => {}
        }
    }
    let is_removed =
        |path: &&String| !current.inputs.contains_key(*path) && !is_covered(path, pending_outputs);
    changes.extend(recorded.inputs.keys().filter(is_removed).cloned().map(Reason::InputRemoved));
    changes
}

fn dependency_changes(current: &Snapshot, recorded: &Snapshot) -> Vec<Reason> {
    let mut changes = Vec::new();
    for (name, result) in &current.dependencies {
        match recorded.dependencies.get(name) {
            None => changes.push(Reason::DependencyAdded(name.clone())),
            Some(old) if old.fingerprint != result.fingerprint => {
                changes.push(Reason::DependencyChanged(name.clone()));
            }
            Some(old) if result.outputs.is_some() && old.outputs != result.outputs => {
                changes.push(Reason::DependencyOutputsChanged(name.clone()));
            }
            Some(_) => {}
        }
    }
    let is_removed = |name: &&String| !current.dependencies.contains_key(*name);
    changes.extend(recorded.dependencies.keys().filter(is_removed).cloned().map(Reason::DependencyRemoved));
    changes
}

fn unfinished_dependencies(current: &Snapshot) -> Vec<String> {
    let unfinished = current.dependencies.iter().filter(|(_, result)| result.outputs.is_none());
    unfinished.map(|(name, _)| name.clone()).collect()
}

/// Joins the first reasons into one line and counts the rest.
pub fn describe(reasons: &[Reason]) -> String {
    let shown: Vec<String> = reasons.iter().take(MAX_SHOWN_REASONS).map(ToString::to_string).collect();
    match reasons.len().saturating_sub(MAX_SHOWN_REASONS) {
        0 => shown.join("; "),
        hidden => format!("{}; and {hidden} more", shown.join("; ")),
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRecord => formatter.write_str("no successful run recorded"),
            Self::Forced => formatter.write_str("forced"),
            Self::AlwaysRuns => formatter.write_str("always runs"),
            Self::CommandsChanged => formatter.write_str("commands changed"),
            Self::EnvironmentChanged(name) => write!(formatter, "environment variable changed: {name}"),
            Self::VariableChanged(name) => write!(formatter, "variable changed: {name}"),
            Self::OutputsChanged => formatter.write_str("outputs were changed after the last run"),
            Self::OutputsNotRecorded => formatter.write_str("outputs were not recorded by the last run"),
            Self::OutputMissing(path) => write!(formatter, "output missing: {path}"),
            Self::InputAdded(path) => write!(formatter, "input added: {path}"),
            Self::InputChanged(path) => write!(formatter, "input changed: {path}"),
            Self::InputRemoved(path) => write!(formatter, "input removed: {path}"),
            Self::DependencyAdded(name) => write!(formatter, "dependency added: {name}"),
            Self::DependencyChanged(name) => write!(formatter, "dependency changed: {name}"),
            Self::DependencyOutputsChanged(name) => {
                write!(formatter, "outputs of dependency changed: {name}")
            }
            Self::DependencyRemoved(name) => write!(formatter, "dependency removed: {name}"),
        }
    }
}
