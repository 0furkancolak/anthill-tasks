//! The progress display below the output: running tasks and how long they have been running.

use std::io::{self, Stdout};
use std::mem;
use std::time::Instant;

use ratatui::backend::CrosstermBackend;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::{Terminal, TerminalOptions, Viewport};

use crate::summary::seconds;

#[cfg(test)]
mod tests;

const MAX_ROWS: u16 = 9;
const TAB: &str = "    ";
const ESCAPE: char = '\x1b';
const BELL: char = '\x07';

/// What the display shows. Kept up to date even while nothing is displayed.
pub struct Progress {
    pub started: Instant,
    pub total: usize,
    pub finished: usize,
    pub failed: usize,
    pub running: Vec<(String, Instant)>,
}

impl Progress {
    pub fn new(total: usize) -> Self {
        Self { started: Instant::now(), total, finished: 0, failed: 0, running: Vec::new() }
    }

    pub fn start(&mut self, task: &str) {
        self.running.push((task.to_owned(), Instant::now()));
    }

    pub fn finish(&mut self, task: &str) {
        self.running.retain(|(name, _)| name != task);
        self.finished += 1;
    }

    /// The longest running tasks come first because they started first.
    fn rows(&self, height: usize) -> Vec<String> {
        let mut heading = format!("{}/{} done, {} running", self.finished, self.total, self.running.len());
        if self.failed > 0 {
            heading.push_str(&format!(", {} failed", self.failed));
        }
        let mut rows = vec![format!("{heading}  {}", elapsed(self.started))];
        let free_rows = height.saturating_sub(1);
        let shown = match self.running.len() > free_rows {
            true => free_rows.saturating_sub(1),
            false => self.running.len(),
        };
        rows.extend(
            self.running[..shown].iter().map(|(name, start)| format!("  {name}  {}", elapsed(*start))),
        );
        if shown < self.running.len() {
            rows.push(format!("  and {} more", self.running.len() - shown));
        }
        rows
    }
}

fn elapsed(since: Instant) -> String {
    seconds(since.elapsed().as_secs_f64())
}

/// The part of the terminal that is redrawn. Everything above it scrolls as usual.
pub struct Display {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    /// Lines that are written above the display with the next redraw.
    pending: Vec<String>,
}

impl Display {
    pub fn open() -> io::Result<Self> {
        let (_, screen_height) = ratatui::crossterm::terminal::size()?;
        let height = MAX_ROWS.min(screen_height / 2).max(1);
        let options = TerminalOptions { viewport: Viewport::Inline(height) };
        let terminal = Terminal::with_options(CrosstermBackend::new(io::stdout()), options)?;
        Ok(Self { terminal, pending: Vec::new() })
    }

    pub fn add_line(&mut self, bytes: &[u8]) {
        self.pending.push(printable(&String::from_utf8_lossy(bytes)));
    }

    pub fn redraw(&mut self, progress: &Progress) -> io::Result<()> {
        self.write_pending()?;
        self.terminal.draw(|frame| {
            let rows = progress.rows(usize::from(frame.area().height));
            let lines: Vec<Line> = rows.into_iter().map(Line::from).collect();
            frame.render_widget(Paragraph::new(lines), frame.area());
        })?;
        Ok(())
    }

    fn write_pending(&mut self) -> io::Result<()> {
        let width = usize::from(self.terminal.size()?.width).max(1);
        let rows: Vec<String> = self.pending.drain(..).flat_map(|line| wrap(&line, width)).collect();
        for part in rows.chunks(usize::from(u16::MAX)) {
            let height = u16::try_from(part.len()).unwrap_or(u16::MAX);
            let lines: Vec<Line> = part.iter().map(|row| Line::from(row.as_str())).collect();
            self.terminal
                .insert_before(height, |buffer| Paragraph::new(lines).render(buffer.area, buffer))?;
        }
        Ok(())
    }

    /// Removes the display. The next output starts where it was.
    pub fn close(mut self) {
        // The terminal may be gone, and then nothing is left to clean up.
        let _ = self.erase();
        if self.terminal.show_cursor().is_err() {
            // Dropping it would report the problem on the same terminal, and panic because that fails.
            mem::forget(self.terminal);
        }
    }

    fn erase(&mut self) -> io::Result<()> {
        self.write_pending()?;
        let start = self.terminal.get_frame().area().as_position();
        self.terminal.clear()?;
        // Clearing leaves the cursor at the end of the last line that was written.
        self.terminal.set_cursor_position(start)
    }
}

/// Removes what would move the cursor or change colors, and so destroy the display.
fn printable(line: &str) -> String {
    // Progress bars rewrite their line. Only the last version matters.
    let line = line.trim_end_matches('\r').rsplit('\r').next().unwrap_or_default();
    let mut text = String::with_capacity(line.len());
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        match character {
            ESCAPE => skip_escape_sequence(&mut characters),
            '\t' => text.push_str(TAB),
            other if other.is_control() => {}
            other => text.push(other),
        }
    }
    text
}

fn skip_escape_sequence(characters: &mut impl Iterator<Item = char>) {
    match characters.next() {
        // Colors and cursor movement end with a letter or one of a few symbols.
        Some('[') => drop(characters.find(|character| ('@'..='~').contains(character))),
        Some(']') => skip_title(characters),
        _ => {}
    }
}

/// Titles and links end with a bell or another escape sequence.
fn skip_title(characters: &mut impl Iterator<Item = char>) {
    if characters.find(|character| [BELL, ESCAPE].contains(character)) == Some(ESCAPE) {
        characters.next();
    }
}

/// Splits a line so that no part is wider than the screen.
fn wrap(line: &str, width: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    let mut used = 0;
    for character in line.chars() {
        let needed = Span::raw(character.to_string()).width();
        if used + needed > width {
            rows.push(String::new());
            used = 0;
        }
        used += needed;
        if let Some(row) = rows.last_mut() {
            row.push(character);
        }
    }
    rows
}
