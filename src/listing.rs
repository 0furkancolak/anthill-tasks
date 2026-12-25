//! `--list`: shows the available tasks.

use crate::config::{Task, Tasks};
use crate::report::{Event, Reporter};

pub fn show(tasks: &Tasks, targets: &[String], reporter: &Reporter) {
    let is_shown = |name: &String| targets.is_empty() || targets.contains(name);
    let shown: Vec<(&String, &Task)> = tasks.iter().filter(|(name, _)| is_shown(name)).collect();
    let width = shown.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    for (name, task) in shown {
        reporter.emit(&Event::TaskListed {
            task: name,
            description: &task.description,
            needs: &task.dependencies,
            width,
        });
    }
}
