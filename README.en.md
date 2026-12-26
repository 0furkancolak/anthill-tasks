<p align="center"><img src="assets/logo/logo.svg" width="160" alt="anthill-tasks logo"></p>

# anthill-tasks

Skips unchanged tasks and runs the rest in parallel, like a small `make`. [Türkçe ve ayrıntılı belge](README.md)

- A task is skipped when its inputs, commands and dependencies are unchanged and its outputs exist. Contents count, not dates.
- Independent tasks run at the same time. Cycles are found before anything runs.
- `--dry-run` explains why each task would run or be skipped.
- `--watch` runs only the affected tasks again when files change.
- A failed or interrupted task never counts as up to date.

## Installation

**macOS and Linux**, with [Homebrew](https://brew.sh). The Mac package runs on Apple Silicon and Intel:

```sh
brew install 0furkancolak/tap/anthill-tasks
```

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install anthill-tasks
```

Installers are on [the page of the latest release](https://github.com/0furkancolak/anthill-tasks/releases/latest): `-setup.exe` for Windows, `.deb` for Debian and Ubuntu. The Windows file is not signed, so Windows warns when it is opened.

From a package: download the archive for your system and `SHA256SUMS` from the Releases page. There are packages for macOS (Apple Silicon and Intel), Linux (x86_64) and Windows (x86_64). Unpack the archive and put the program into a directory of your `PATH`:

```sh
mkdir -p ~/.local/bin
cp anthill-tasks-*/anthill-tasks ~/.local/bin/
```

The Mac package is signed and approved by Apple. The Windows package is not signed, so Windows warns when a copy downloaded by hand is opened.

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

On Windows `cmd` runs the commands, so they are written for it: `%mode%` instead of `$mode`, and one line for each command. `anthill-tasks --init` writes an example that fits the system. `cmd` puts values into the text of the command, so a variable of `[vars]` that contains `"`, `%`, `&`, `|`, `<`, `>`, `^` or a line break is refused. Put quotes around values with parentheses: `"%mode%"`. `only = "windows"` limits a task to Windows, and the `sh` of Git can be called as `sh build.sh`.

`anthill-tasks --help` lists every option. The [Turkish README](README.md) describes all task settings, the output cache, included files, JSON events and exit codes.

## Limits

- On macOS it was only tried on macOS 27.3, Apple M4: all tests, the example project, `--watch`, no process left after Ctrl+C, SIGTERM or a closed terminal, an interactive task, the live progress, and completion in zsh, bash 3.2 and bash 5.3. **Not tried:** fish completion and older macOS versions. The Intel part was tried with Rosetta, not on a real Intel Mac.
- On Windows the tests run on a Windows Server 2022 machine of GitHub, but nobody has used it by hand. **Not tried there:** the live progress in a real console window, an interactive task that reads the keyboard, and closing the window.
- Missing on Windows: outputs with links are not cached (the task runs as usual, with a warning), of the permissions only the read-only mark is stored, and there is no completion for PowerShell. Output that is not UTF-8 is shown with `�`; `chcp 65001 >nul &&` in front of the command helps. The directory `.anthill-tasks` has the permissions of the project directory, so outside your user folder others may be able to read the records.
- On Windows, processes are asked to stop with Ctrl+Break and are ended after 2 seconds through a job object, also when anthill-tasks itself is killed. The exit code after Ctrl+Break is 149.
- Paths are compared as they are written. On the usual macOS and Windows disks `build/a` and `Build/A` are the same file, but overlapping outputs or missing `deps` are then not noticed. A pattern with a letter such as `ü` matches only names that store it in the same Unicode form.
- Only what a task lists is tracked. Other files, environment variables or a new compiler version do not make it run again.
- A task that reads the output of another one must list it in `deps`. A missing entry causes a warning when `inputs` and `outputs` show it.
- Background processes of a task are ended with the task, so it cannot start a permanent server.
- Only one run at a time is possible in a directory, and `--watch` counts as one.
- The output cache is local. There is no remote cache.

## Licence

[Apache-2.0](LICENSE). The licences of the included open source software are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Please report security problems as described in [SECURITY.md](SECURITY.md).
