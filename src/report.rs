//! Everything that is said about tasks, as text for people or as JSON for programs.

use serde::{Serialize, Serializer};

use crate::console;
use crate::error::Error;
use crate::summary::{Detail, Summary, seconds};

const MAX_SHOWN_FILES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event<'a> {
    TaskStarted {
        task: &'a str,
        reasons: Vec<String>,
        #[serde(skip)]
        summary: String,
    },
    TaskSkipped {
        task: &'a str,
        reason: &'a str,
    },
    TaskRestored {
        task: &'a str,
        reason: String,
    },
    TaskRetried {
        task: &'a str,
        error: String,
        attempt: u32,
        attempts: u32,
    },
    TaskFinished {
        task: &'a str,
        seconds: f64,
    },
    TaskFailed {
        task: &'a str,
        error: String,
        seconds: f64,
    },
    Output {
        task: &'a str,
        #[serde(serialize_with = "as_text")]
        line: &'a [u8],
    },
    Watching {
        files: usize,
    },
    FilesChanged {
        files: Vec<String>,
    },
    /// A problem that ends neither the program nor belongs to a task.
    Error {
        message: String,
    },
    Warning {
        message: String,
    },
    TaskPlanned {
        task: &'a str,
        verdict: &'a str,
        explanation: String,
        #[serde(skip)]
        width: usize,
    },
    TaskListed {
        task: &'a str,
        description: &'a str,
        needs: &'a [String],
        only: &'a [String],
        #[serde(skip)]
        width: usize,
    },
    RunFinished {
        #[serde(flatten)]
        summary: &'a Summary<'a>,
        #[serde(skip)]
        detail: Detail,
    },
}

/// JSON strings cannot hold arbitrary bytes, so invalid ones are replaced.
fn as_text<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&String::from_utf8_lossy(bytes))
}

pub struct Reporter {
    format: Format,
}

impl Reporter {
    pub fn new(format: Format) -> Self {
        Self { format }
    }

    pub fn emit(&self, event: &Event<'_>) {
        match self.format {
            Format::Json => print_json(event),
            Format::Text => print_text(event),
        }
    }

    pub fn error(&self, error: &Error) {
        self.emit(&Event::Error { message: error.to_string() });
    }

    pub fn warn(&self, message: impl Into<String>) {
        self.emit(&Event::Warning { message: message.into() });
    }
}

fn print_json(event: &Event<'_>) {
    match serde_json::to_string(event) {
        Ok(text) => console::line(&text),
        Err(error) => console::error(&format!("cannot encode an event as JSON: {error}")),
    }
}

fn print_text(event: &Event<'_>) {
    match event {
        Event::TaskStarted { task, summary, .. } => console::line(&format!("run   {task}: {summary}")),
        Event::TaskSkipped { task, reason } => console::line(&format!("skip  {task}: {reason}")),
        Event::TaskRestored { task, reason } => console::line(&format!("cache {task}: {reason}")),
        Event::TaskRetried { task, error, attempt, attempts } => {
            console::line(&format!("retry {task}: {error}, attempt {attempt} of {attempts}"));
        }
        Event::TaskFinished { task, seconds: time } => {
            console::line(&format!("done  {task} ({})", seconds(*time)));
        }
        Event::TaskFailed { task, error, .. } => console::error(&format!("task '{task}': {error}")),
        Event::Output { task, line } => console::task_output(task, line),
        Event::Watching { files } => {
            console::line(&format!("watching {files} files, Ctrl+C to stop"));
        }
        Event::FilesChanged { files } => console::line(&format!("changed: {}", shorten(files))),
        Event::Error { message } => console::error(message),
        Event::Warning { message } => console::warning(message),
        Event::TaskPlanned { task, verdict, explanation, width } => {
            console::line(&format!("{verdict:<5}  {task:<width$}  {explanation}"));
        }
        Event::TaskListed { task, description, needs, only, width } => {
            let details = join_words(&[description, &note("needs", needs), &note("only", only)]);
            console::line(format!("{task:<width$}  {details}").trim_end());
        }
        Event::RunFinished { summary, detail } => {
            summary.text_lines(*detail).iter().for_each(|line| console::line(line));
        }
    }
}

fn shorten(names: &[String]) -> String {
    let shown = names[..names.len().min(MAX_SHOWN_FILES)].join(", ");
    match names.len().saturating_sub(MAX_SHOWN_FILES) {
        0 => shown,
        hidden => format!("{shown}, and {hidden} more"),
    }
}

fn note(label: &str, names: &[String]) -> String {
    match names.is_empty() {
        true => String::new(),
        false => format!("({label} {})", names.join(", ")),
    }
}

fn join_words(words: &[&str]) -> String {
    words.iter().filter(|word| !word.is_empty()).copied().collect::<Vec<_>>().join(" ")
}
