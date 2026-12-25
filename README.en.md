<p align="center"><img src="assets/logo/logo.svg" width="160" alt="anthill-tasks logo"></p>

# anthill-tasks

Skips unchanged tasks and runs the rest in parallel, like a small `make`. [Türkçe ve ayrıntılı belge](README.md)

- A task is skipped when its inputs, commands and dependencies are unchanged and its outputs exist. Contents count, not dates.
- Independent tasks run at the same time. Cycles are found before anything runs.
- `--dry-run` explains why each task would run or be skipped.
- `--watch` runs only the affected tasks again when files change.
- A failed or interrupted task never counts as up to date.

## Installation

From a package: download the archive for your system and `SHA256SUMS` from the Releases page. There are packages for macOS (Apple Silicon) and Linux (x86_64). Unpack the archive and put the program into a directory of your `PATH`:

```sh
mkdir -p ~/.local/bin
cp anthill-tasks-*/anthill-tasks ~/.local/bin/
```

macOS blocks a downloaded program that is not signed by a registered developer. After the first attempt you can allow it in System Settings → Privacy & Security.

From source, with Rust 1.89 or newer, in the directory of this repository:

```sh
cargo install --locked --path .
```

## Example

`anthill-tasks --init` writes a working `tasks.toml`. A task looks like this:

```toml
[vars]
mode = "debug"

[tasks.build]
description = "Compiles the program"
inputs = ["src/**"]
outputs = ["build/app"]
vars = ["mode"]
commands = ['./compile.sh --mode "$mode" --output build/app']

[tasks.test]
inputs = ["build/app"]
deps = ["build"]
commands = ["./test.sh"]
```

```sh
anthill-tasks                          # everything that is not up to date
anthill-tasks build --set mode=release # one task, with another value of a variable
anthill-tasks --dry-run                # what would run, and why
anthill-tasks --watch                  # run again on every change
anthill-tasks --graph mermaid          # the dependencies as a diagram
```

`anthill-tasks --help` lists every option. The [Turkish README](README.md) describes all task settings, the output cache, included files, JSON events and exit codes.

## Limits

- On macOS it was only tried on macOS 27.3, Apple M4: all tests, the example project, `--watch`, no process left after Ctrl+C, SIGTERM or a closed terminal, an interactive task, the live progress, and completion in zsh, bash 3.2 and bash 5.3. **Not tried:** installing the package, the Gatekeeper permission, fish completion, Intel Macs and older macOS versions. Windows is not supported.
- Paths are compared as they are written. On the usual macOS disks `build/a` and `Build/A` are the same file, but overlapping outputs or missing `deps` are then not noticed. A pattern with a letter such as `ü` matches only names that store it in the same Unicode form.
- Only what a task lists is tracked. Other files, environment variables or a new compiler version do not make it run again.
- A task that reads the output of another one must list it in `deps`. A missing entry causes a warning when `inputs` and `outputs` show it.
- Background processes of a task are ended with the task, so it cannot start a permanent server.
- Only one run at a time is possible in a directory, and `--watch` counts as one.
- The output cache is local. There is no remote cache.

## Licence

[MIT](LICENSE). The licences of the included open source software are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Please report security problems as described in [SECURITY.md](SECURITY.md).
