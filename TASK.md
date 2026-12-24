# anthill-tasks

Değişmeyen işi atlar, kalanı paralel yürütür (küçük make).

## Requirements

- Tasks in a TOML file with inputs (globs), outputs, dependencies and commands.
- Skip a task when the hash of its inputs, command and dependencies is unchanged and its outputs exist.
- Run independent tasks in parallel with a job limit; reject cycles; stop on failure with a message that names the task.
- A failed or interrupted task is never recorded as up to date.
- `--dry-run` explains why each task would run or be skipped.
- `always = true` runs a task every time; `--force [TASK]...` does so for one run.
- `env = ["NAME"]` reruns a task when a listed environment variable changes. Values are never shown or stored in plain text.
- `--list` shows tasks with their `description` and dependencies. A mistyped task name gets a suggestion.
- `--keep-going` continues with independent tasks after a failure. The summary names failed and unfinished tasks and shows task durations.
- File hashes are remembered by size and times without missing quick changes; `--no-cache` turns this off.
- Warn when a task reads the output of another task that is not in its `deps`.
- Task files and records of earlier versions keep working.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
