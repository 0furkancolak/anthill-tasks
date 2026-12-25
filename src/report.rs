//! Everything that is said about tasks, as text for people or as JSON for programs.

use std::io::{self, IsTerminal};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::{Serialize, Serializer};

use crate::console;
use crate::error::Error;
use crate::live::{Display, Progress};
use crate::summary::{Detail, Summary, seconds};

/// A run that ends sooner does not need a display, which would only flicker.
const TIME_BEFORE_DISPLAY: Duration = Duration::from_millis(300);
const REDRAW_INTERVAL: Duration = Duration::from_millis(100);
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
    screen: Mutex<Screen>,
}

/// The progress of the current run and, on a terminal, its display.
#[derive(Default)]
struct Screen {
    progress: Option<Progress>,
    display: Option<Display>,
    is_paused: bool,
}

/// Shows the progress of a run until it is dropped.
pub struct ProgressDisplay {
    reporter: Arc<Reporter>,
    /// Dropping the sender ends the thread.
    updater: Option<(Sender<()>, JoinHandle<()>)>,
}

impl Reporter {
    pub fn new(format: Format) -> Self {
        Self { format, screen: Mutex::default() }
    }

    pub fn emit(&self, event: &Event<'_>) {
        let mut screen = self.screen();
        match self.format {
            Format::Json => print_json(event),
            Format::Text => {
                screen.follow(event);
                text_lines(event).iter().for_each(|line| screen.print(line));
            }
        }
    }

    pub fn error(&self, error: &Error) {
        self.emit(&Event::Error { message: error.to_string() });
    }

    pub fn warn(&self, message: impl Into<String>) {
        self.emit(&Event::Warning { message: message.into() });
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn show_progress(self: &Arc<Self>, total: usize) -> ProgressDisplay {
        self.screen().progress = Some(Progress::new(total));
        let (sender, stop) = mpsc::channel();
        let reporter = Arc::clone(self);
        let thread = thread::spawn(move || reporter.update_display(&stop));
        ProgressDisplay { reporter: Arc::clone(self), updater: Some((sender, thread)) }
    }

    /// Gives up without a message if the terminal does not support the display.
    fn update_display(&self, stop: &Receiver<()>) {
        let mut wait = TIME_BEFORE_DISPLAY;
        while stop.recv_timeout(wait) == Err(RecvTimeoutError::Timeout) {
            if self.screen().update_display().is_err() {
                return;
            }
            wait = REDRAW_INTERVAL;
        }
    }

    /// Frees the terminal for a task that uses it itself.
    pub fn pause_display(&self) {
        let mut screen = self.screen();
        screen.close_display();
        screen.is_paused = true;
    }

    pub fn resume_display(&self) {
        self.screen().is_paused = false;
    }

    fn screen(&self) -> MutexGuard<'_, Screen> {
        self.screen.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for ProgressDisplay {
    fn drop(&mut self) {
        if let Some((sender, thread)) = self.updater.take() {
            drop(sender);
            let _ = thread.join();
        }
        let mut screen = self.reporter.screen();
        screen.close_display();
        screen.progress = None;
    }
}

impl Screen {
    fn follow(&mut self, event: &Event<'_>) {
        let Some(progress) = &mut self.progress else { return };
        match event {
            Event::TaskStarted { task, .. } => progress.start(task),
            Event::TaskFinished { task, .. }
            | Event::TaskSkipped { task, .. }
            | Event::TaskRestored { task, .. } => progress.finish(task),
            Event::TaskFailed { task, .. } => {
                progress.finish(task);
                progress.failed += 1;
            }
            _ => {}
        }
    }

    fn print(&mut self, line: &Line) {
        let is_on_screen = line.stream == Stream::Output || io::stderr().is_terminal();
        match &mut self.display {
            Some(display) if is_on_screen => display.add_line(&line.text),
            _ => line.write(),
        }
    }

    fn update_display(&mut self) -> io::Result<()> {
        let Some(progress) = self.progress.as_ref().filter(|_| !self.is_paused) else { return Ok(()) };
        if self.display.is_none() {
            self.display = Some(Display::open()?);
        }
        match &mut self.display {
            Some(display) => display.redraw(progress),
            None => Ok(()),
        }
    }

    fn close_display(&mut self) {
        if let Some(display) = self.display.take() {
            let _ = display.close();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stream {
    Output,
    Error,
}

struct Line {
    stream: Stream,
    text: Vec<u8>,
}

impl Line {
    fn output(text: impl Into<Vec<u8>>) -> Self {
        Self { stream: Stream::Output, text: text.into() }
    }

    fn error(text: impl Into<Vec<u8>>) -> Self {
        Self { stream: Stream::Error, text: text.into() }
    }

    fn write(&self) {
        match self.stream {
            Stream::Output => console::write_line(io::stdout().lock(), &self.text),
            Stream::Error => console::write_line(io::stderr().lock(), &self.text),
        }
    }
}

fn print_json(event: &Event<'_>) {
    match serde_json::to_string(event) {
        Ok(text) => console::line(&text),
        Err(error) => console::error(&format!("cannot encode an event as JSON: {error}")),
    }
}

fn text_lines(event: &Event<'_>) -> Vec<Line> {
    let line = match event {
        Event::TaskStarted { task, summary, .. } => Line::output(format!("run   {task}: {summary}")),
        Event::TaskSkipped { task, reason } => Line::output(format!("skip  {task}: {reason}")),
        Event::TaskRestored { task, reason } => Line::output(format!("cache {task}: {reason}")),
        Event::TaskRetried { task, error, attempt, attempts } => {
            Line::output(format!("retry {task}: {error}, attempt {attempt} of {attempts}"))
        }
        Event::TaskFinished { task, seconds: time } => {
            Line::output(format!("done  {task} ({})", seconds(*time)))
        }
        Event::TaskFailed { task, error, .. } => Line::error(format!("error: task '{task}': {error}")),
        Event::Output { task, line } => Line::output([format!("[{task}] ").as_bytes(), line].concat()),
        Event::Watching { files } => Line::output(format!("watching {files} files, Ctrl+C to stop")),
        Event::FilesChanged { files } => Line::output(format!("changed: {}", shorten(files))),
        Event::Error { message } => Line::error(format!("error: {message}")),
        Event::Warning { message } => Line::error(format!("warning: {message}")),
        Event::TaskPlanned { task, verdict, explanation, width } => {
            Line::output(format!("{verdict:<5}  {task:<width$}  {explanation}"))
        }
        Event::TaskListed { task, description, needs, only, width } => {
            let details = join_words(&[description, &note("needs", needs), &note("only", only)]);
            Line::output(format!("{task:<width$}  {details}").trim_end())
        }
        Event::RunFinished { summary, detail } => {
            return summary.text_lines(*detail).into_iter().map(Line::output).collect();
        }
    };
    vec![line]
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
