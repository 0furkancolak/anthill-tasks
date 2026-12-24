//! `--list`: shows the available tasks.

use crate::config::{Task, Tasks};
use crate::console;

pub fn show(tasks: &Tasks, targets: &[String]) {
    let is_shown = |name: &String| targets.is_empty() || targets.contains(name);
    let shown: Vec<(&String, &Task)> = tasks.iter().filter(|(name, _)| is_shown(name)).collect();
    let width = shown.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    for (name, task) in shown {
        console::line(format!("{name:<width$}  {}", details(task)).trim_end());
    }
}

fn details(task: &Task) -> String {
    let needs = match task.dependencies.is_empty() {
        true => String::new(),
        false => format!("(needs {})", task.dependencies.join(", ")),
    };
    [task.description.as_str(), &needs].join(" ").trim().to_owned()
}
