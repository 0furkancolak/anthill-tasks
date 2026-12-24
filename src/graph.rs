use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::config::Tasks;
use crate::error::Error;
use crate::suggestion;

#[cfg(test)]
mod tests;

/// Rejects unknown dependencies and cycles, even in tasks that are not selected.
pub fn validate(tasks: &Tasks) -> Result<(), Error> {
    for (name, task) in tasks {
        if let Some(unknown) = task.dependencies.iter().find(|dependency| !tasks.contains_key(*dependency)) {
            return Err(Error::new(format!("task '{name}' depends on {}", describe_unknown(tasks, unknown))));
        }
    }
    topological_order(tasks).map(|_| ())
}

fn describe_unknown(tasks: &Tasks, name: &str) -> String {
    format!("unknown task '{name}'{}", suggestion::hint(name, tasks.keys()))
}

/// The targets and everything they depend on, dependencies first. No targets means all tasks.
pub fn execution_order<'a>(tasks: &'a Tasks, targets: &[String]) -> Result<Vec<&'a str>, Error> {
    let order = topological_order(tasks)?;
    if targets.is_empty() {
        return Ok(order);
    }
    let mut selected = BTreeSet::new();
    for target in targets {
        let (name, _) =
            tasks.get_key_value(target).ok_or_else(|| Error::new(describe_unknown(tasks, target)))?;
        selected.insert(name.as_str());
        selected.extend(upstream(tasks, name));
    }
    Ok(order.into_iter().filter(|name| selected.contains(name)).collect())
}

/// Every direct and indirect dependency of a task.
pub fn upstream<'a>(tasks: &'a Tasks, name: &str) -> BTreeSet<&'a str> {
    let mut found = BTreeSet::new();
    let mut pending: Vec<&str> = direct_dependencies(tasks, name).collect();
    while let Some(dependency) = pending.pop() {
        if found.insert(dependency) {
            pending.extend(direct_dependencies(tasks, dependency));
        }
    }
    found
}

fn direct_dependencies<'a>(tasks: &'a Tasks, name: &str) -> impl Iterator<Item = &'a str> {
    tasks.get(name).into_iter().flat_map(|task| task.dependencies.iter().map(String::as_str))
}

fn topological_order(tasks: &Tasks) -> Result<Vec<&str>, Error> {
    let mut unmet: BTreeMap<&str, BTreeSet<&str>> =
        tasks.keys().map(|name| (name.as_str(), direct_dependencies(tasks, name).collect())).collect();
    let mut ready: VecDeque<&str> =
        unmet.iter().filter(|(_, dependencies)| dependencies.is_empty()).map(|(name, _)| *name).collect();
    let mut order = Vec::with_capacity(tasks.len());
    while let Some(finished) = ready.pop_front() {
        unmet.remove(finished);
        order.push(finished);
        for (name, dependencies) in &mut unmet {
            if dependencies.remove(finished) && dependencies.is_empty() {
                ready.push_back(name);
            }
        }
    }
    match unmet.keys().next() {
        None => Ok(order),
        Some(start) => Err(Error::new(format!("dependency cycle: {}", describe_cycle(&unmet, start)))),
    }
}

/// Every task left in `unmet` waits for another one in it, so following them must revisit a task.
fn describe_cycle<'a>(unmet: &BTreeMap<&'a str, BTreeSet<&'a str>>, start: &'a str) -> String {
    let mut path: Vec<&str> = Vec::new();
    let mut current = start;
    while !path.contains(&current) {
        path.push(current);
        current = unmet.get(current).and_then(|dependencies| dependencies.first()).copied().unwrap_or(start);
    }
    let cycle_members = path.iter().skip_while(|name| **name != current);
    cycle_members.chain([&current]).copied().collect::<Vec<_>>().join(" -> ")
}
