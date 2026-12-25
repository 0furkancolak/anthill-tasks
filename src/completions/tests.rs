use super::*;
use crate::cli;

/// The options in the help text, without their dashes.
fn options() -> Vec<&'static str> {
    let words = cli::HELP.lines().skip_while(|line| *line != "Options:").flat_map(str::split_whitespace);
    words.filter_map(|word| word.strip_prefix("--")).collect()
}

#[test]
fn every_option_is_completed_in_every_shell() {
    let options = options();
    assert!(options.contains(&"watch") && options.contains(&"completions"));
    for shell in [CompletionShell::Bash, CompletionShell::Zsh, CompletionShell::Fish] {
        let words: Vec<&str> =
            script(shell).split(|letter: char| !letter.is_ascii_alphabetic() && letter != '-').collect();
        for option in &options {
            let long = format!("--{option}");
            // Fish declares `--watch` as `-l watch`.
            let is_known =
                words.contains(&long.as_str()) || words.windows(2).any(|pair| pair == ["-l", option]);
            assert!(is_known, "{shell:?} does not complete {long}");
        }
    }
}
