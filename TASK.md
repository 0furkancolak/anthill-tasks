# anthill-tasks

Değişmeyen işi atlar, kalanı paralel yürütür (küçük make).

## Requirements

- Tasks in a TOML file with inputs (globs), outputs, dependencies and commands.
- Skip a task when the hash of its inputs, command and dependencies is unchanged and its outputs exist.
- Run independent tasks in parallel with a job limit; reject cycles; stop on failure with a message that names the task.
- A failed or interrupted task is never recorded as up to date.
- `--dry-run` explains why each task would run or be skipped.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
