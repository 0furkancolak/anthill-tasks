//! What happened during a run, reported at its end.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::config::Tasks;
use crate::graph;

#[cfg(test)]
mod tests;

const MAX_SHOWN_TIMES: usize = 10;

#[derive(Default, Serialize)]
pub struct Summary<'a> {
    pub ran: usize,
    pub skipped: usize,
    pub restored: usize,
    pub failed: Vec<&'a str>,
    pub not_finished: Vec<Unfinished<'a>>,
    /// Tasks that ran or failed, slowest first.
    pub times: Vec<TaskTime<'a>>,
    pub critical_path: Option<CriticalPath<'a>>,
    pub seconds: f64,
    pub interrupted_by: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TaskTime<'a> {
    pub task: &'a str,
    pub seconds: f64,
}

#[derive(Serialize)]
pub struct Unfinished<'a> {
    pub task: &'a str,
    /// Dependencies that kept the task from starting because of a failure.
    pub needs: Vec<&'a str>,
}

/// The chain of dependent tasks that took longest. More parallelism cannot make a run shorter.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CriticalPath<'a> {
    pub tasks: Vec<&'a str>,
    pub seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    Brief,
    Timings,
}

impl<'a> Summary<'a> {
    pub fn add_unfinished(&mut self, names: &[&'a str], tasks: &'a Tasks) {
        let is_blocked =
            |task: &str| graph::upstream(tasks, task).iter().any(|name| self.failed.contains(name));
        let is_blocker = |dependency: &&str| self.failed.contains(dependency) || is_blocked(dependency);
        let blockers = |name: &str| tasks[name].dependencies.iter().map(String::as_str).filter(is_blocker);
        self.not_finished =
            names.iter().map(|task| Unfinished { task, needs: blockers(task).collect() }).collect();
    }

    /// `order` lists dependencies first.
    pub fn add_times(&mut self, mut times: Vec<TaskTime<'a>>, order: &[&'a str], tasks: &'a Tasks) {
        self.critical_path = critical_path(&times, order, tasks);
        times.sort_by(|first, second| second.seconds.total_cmp(&first.seconds));
        self.times = times;
    }

    pub fn text_lines(&self, detail: Detail) -> Vec<String> {
        let mut lines = vec![self.counts()];
        if !self.times.is_empty() {
            match detail {
                Detail::Brief => lines.push(format!("times: {}", self.brief_times())),
                Detail::Timings => lines.extend(self.all_times()),
            }
        }
        if !self.failed.is_empty() {
            lines.push(format!("failed: {}", self.failed.join(", ")));
        }
        if !self.not_finished.is_empty() {
            let names: Vec<String> = self.not_finished.iter().map(Unfinished::describe).collect();
            lines.push(format!("not finished: {}", names.join(", ")));
        }
        lines
    }

    fn counts(&self) -> String {
        let mut text = format!("{} ran, {} skipped", self.ran, self.skipped);
        let others = [
            (self.restored, "restored"),
            (self.failed.len(), "failed"),
            (self.not_finished.len(), "not finished"),
        ];
        for (count, label) in others {
            if count > 0 {
                text.push_str(&format!(", {count} {label}"));
            }
        }
        format!("{text} in {}", seconds(self.seconds))
    }

    fn brief_times(&self) -> String {
        let shown = self.times.iter().take(MAX_SHOWN_TIMES);
        let shown: Vec<String> =
            shown.map(|time| format!("{} {}", time.task, seconds(time.seconds))).collect();
        match self.times.len().saturating_sub(MAX_SHOWN_TIMES) {
            0 => shown.join(", "),
            hidden => format!("{}, and {hidden} more", shown.join(", ")),
        }
    }

    fn all_times(&self) -> Vec<String> {
        let width = self.times.iter().map(|time| time.task.len()).max().unwrap_or(0);
        let mut lines = vec!["timings:".to_owned()];
        lines.extend(
            self.times.iter().map(|time| format!("  {:<width$}  {}", time.task, seconds(time.seconds))),
        );
        if let Some(path) = &self.critical_path {
            let (path_time, total) = (seconds(path.seconds), seconds(self.seconds));
            lines.push(format!("critical path: {} ({path_time} of {total})", path.tasks.join(" -> ")));
        }
        lines
    }
}

impl Unfinished<'_> {
    fn describe(&self) -> String {
        match self.needs.is_empty() {
            true => self.task.to_owned(),
            false => format!("{} (needs {})", self.task, self.needs.join(", ")),
        }
    }
}

fn critical_path<'a>(
    times: &[TaskTime<'a>],
    order: &[&'a str],
    tasks: &'a Tasks,
) -> Option<CriticalPath<'a>> {
    let times: BTreeMap<&str, f64> = times.iter().map(|time| (time.task, time.seconds)).collect();
    let mut longest_up_to: BTreeMap<&str, CriticalPath<'a>> = BTreeMap::new();
    for name in order {
        let before = tasks[*name].dependencies.iter().filter_map(|name| longest_up_to.get(name.as_str()));
        let mut path = before.max_by(|a, b| a.seconds.total_cmp(&b.seconds)).cloned().unwrap_or_default();
        if let Some(time) = times.get(name) {
            path.tasks.push(name);
            path.seconds += time;
        }
        longest_up_to.insert(name, path);
    }
    let longest = longest_up_to.into_values().max_by(|a, b| a.seconds.total_cmp(&b.seconds));
    longest.filter(|path| !path.tasks.is_empty())
}

pub fn seconds(time: f64) -> String {
    format!("{time:.2} s")
}
