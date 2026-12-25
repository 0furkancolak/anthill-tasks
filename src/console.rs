//! Terminal output. Write errors are ignored on purpose: a closed pipe such as
//! `anthill-tasks | head` must not abort tasks half way, as `println!` would.

use std::io::{self, Write};

pub fn line(text: &str) {
    write_line(io::stdout().lock(), text.as_bytes());
}

pub fn error(text: &str) {
    write_line(io::stderr().lock(), format!("error: {text}").as_bytes());
}

pub fn warning(text: &str) {
    write_line(io::stderr().lock(), format!("warning: {text}").as_bytes());
}

pub fn write_line(mut destination: impl Write, text: &[u8]) {
    let _ = destination.write_all(&[text, b"\n"].concat());
}
