# Changelog

## 0.2.0

- The licence is Apache-2.0 instead of MIT
- A setup program for Windows and a `.deb` package for Debian and Ubuntu
- The Mac package also runs on Macs with an Intel processor.
- A package for Windows (x86_64). Commands run with `cmd`, and `only` accepts `"windows"`.
- Installation with Homebrew and Scoop.

## 0.1.0

First version.

- Tasks in a TOML file with inputs, outputs, dependencies and commands. Unchanged tasks are skipped, independent ones run in parallel, cycles are rejected before anything runs.
- `--dry-run` explains why a task would run, `--list` and `--graph mermaid|dot` show the tasks.
- `--watch` runs affected tasks again when inputs or tasks files change.
- `--keep-going`, `--force`, `--no-cache` and `--jobs` control a run.
- Task settings: `env`, `vars`, `always`, `timeout_secs`, `retries`, `only`, `interactive`, `verify_outputs`, `cache`.
- Variables with `--set NAME=VALUE`, and `[include]` for the tasks files of subdirectories.
- Optional local output cache with a size limit.
- Live progress on a terminal, `--json` events for programs, `--timings` for the slowest chain of tasks.
- `--init` writes a sample file, `--completions` supports bash, zsh and fish.
