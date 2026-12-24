//! What happened during a run, printed at its end.

use std::time::Duration;

use crate::config::Tasks;
use crate::console;
use crate::graph;

const MAX_SHOWN_TIMES: usize = 10;

#[derive(Default)]
pub struct Summary<'a> {
    pub ran: usize,
    pub skipped: usize,
    pub failed: Vec<&'a str>,
    pub not_finished: Vec<&'a str>,
    pub times: Vec<(&'a str, Duration)>,
    pub total_time: Duration,
    pub interrupted_by: Option<u8>,
}

impl Summary<'_> {
    pub fn print(mut self, tasks: &Tasks) -> Self {
        console::line(&self.counts());
        if !self.times.is_empty() {
            self.times.sort_by_key(|(_, time)| std::cmp::Reverse(*time));
            console::line(&format!("times: {}", self.describe_times()));
        }
        if !self.failed.is_empty() {
            console::line(&format!("failed: {}", self.failed.join(", ")));
        }
        if !self.not_finished.is_empty() {
            let names: Vec<String> = self.not_finished.iter().map(|name| self.explain(name, tasks)).collect();
            console::line(&format!("not finished: {}", names.join(", ")));
        }
        self
    }

    fn counts(&self) -> String {
        let mut text = format!("{} ran, {} skipped", self.ran, self.skipped);
        for (count, label) in [(self.failed.len(), "failed"), (self.not_finished.len(), "not finished")] {
            if count > 0 {
                text.push_str(&format!(", {count} {label}"));
            }
        }
        format!("{text} in {}", seconds(self.total_time))
    }

    fn describe_times(&self) -> String {
        let shown = self.times.iter().take(MAX_SHOWN_TIMES);
        let shown: Vec<String> = shown.map(|(name, time)| format!("{name} {}", seconds(*time))).collect();
        match self.times.len().saturating_sub(MAX_SHOWN_TIMES) {
            0 => shown.join(", "),
            hidden => format!("{}, and {hidden} more", shown.join(", ")),
        }
    }

    /// Names the dependencies that kept a task from starting because of a failure.
    fn explain(&self, name: &str, tasks: &Tasks) -> String {
        let is_blocked =
            |task: &str| graph::upstream(tasks, task).iter().any(|name| self.failed.contains(name));
        let is_blocker = |dependency: &&str| self.failed.contains(dependency) || is_blocked(dependency);
        let blockers: Vec<&str> =
            tasks[name].dependencies.iter().map(String::as_str).filter(is_blocker).collect();
        match blockers.is_empty() {
            true => name.to_owned(),
            false => format!("{name} (needs {})", blockers.join(", ")),
        }
    }
}

pub fn seconds(time: Duration) -> String {
    format!("{:.2} s", time.as_secs_f64())
}
