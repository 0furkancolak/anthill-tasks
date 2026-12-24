//! Terminal output. Write errors are ignored on purpose: a closed pipe such as
//! `anthill-tasks | head` must not abort tasks half way, as `println!` would.

use std::io::{self, Write};

pub fn line(text: &str) {
    let _ = writeln!(io::stdout().lock(), "{text}");
}

pub fn error(text: &str) {
    let _ = writeln!(io::stderr().lock(), "error: {text}");
}

pub fn warning(text: &str) {
    let _ = writeln!(io::stderr().lock(), "warning: {text}");
}

/// Writes one line of task output, prefixed with the name of the task.
pub fn task_output(mut destination: impl Write, task: &str, text: &[u8]) {
    let mut message = format!("[{task}] ").into_bytes();
    message.extend_from_slice(text);
    message.push(b'\n');
    let _ = destination.write_all(&message);
}
