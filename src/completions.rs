//! `--completions`: scripts with which a shell completes options and task names.

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionShell {
    Bash,
    Zsh,
    Fish,
}

pub fn script(shell: CompletionShell) -> &'static str {
    match shell {
        CompletionShell::Bash => include_str!("completions/anthill-tasks.bash"),
        CompletionShell::Zsh => include_str!("completions/anthill-tasks.zsh"),
        CompletionShell::Fish => include_str!("completions/anthill-tasks.fish"),
    }
}
