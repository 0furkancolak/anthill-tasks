<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="">

<h1>Anthill Tasks</h1>

Runs the commands of your project, skips every task whose inputs have not changed and runs the rest in parallel.

[Website](https://anthill-tasks.nafru.com/en/) | [Download](https://github.com/0furkancolak/anthill-tasks/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

English | [Türkçe](README.tr.md) | [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/0furkancolak/anthill-tasks)](https://github.com/0furkancolak/anthill-tasks/releases/latest)
[![CI](https://github.com/0furkancolak/anthill-tasks/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/anthill-tasks/actions/workflows/ci.yml)
[![Licence](https://img.shields.io/badge/Licence-Apache--2.0-blue)](LICENSE)

</div>

![Anthill Tasks explains which tasks would run and why, runs only the changed ones and prints the dependencies as a diagram](docs/ekran.png)

## Why

Your project has a few steps: compile, compress, build the docs, test. In a script, all of them run every time. `make` looks at file dates, so switching a git branch repeats work although nothing really changed.

Anthill Tasks compares the contents of files. A task with the same inputs, commands and dependencies is skipped, and tasks that do not wait for each other run at the same time.

## Features

- **Says why.** `--dry-run` explains for every task why it would run or be skipped, without running anything.
- **Finds mistakes first.** Cycles, unknown fields and two tasks that write the same output are errors before anything starts.
- **Repeats unfinished work.** A task that failed, ran out of time or was interrupted never counts as up to date.
- **Leaves no process behind.** Ctrl+C or a closed terminal also ends the child processes of every task.
- **Watches your files.** `--watch` runs only the affected tasks again when an input changes.
- **Brings outputs back.** An optional local cache restores the output when you return to an earlier input.
- **Grows with the project.** Variables with `--set`, tasks files for subdirectories, retries, time limits and tasks for a single system.
- **Readable by programs.** `--json` prints every event as a line of JSON, and `--graph` writes a Mermaid or DOT diagram.

## Install

**macOS and Linux**, with [Homebrew](https://brew.sh):

```sh
brew install 0furkancolak/tap/anthill-tasks
```

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install anthill-tasks
```

**Installers and archives** are on [the page of the latest release](https://github.com/0furkancolak/anthill-tasks/releases/latest):

| System | File |
| --- | --- |
| Windows (x86_64) | `-setup.exe`, installs for your user and adds the program to `PATH`, or `.zip` |
| Debian and Ubuntu (x86_64) | `.deb` |
| Other Linux (x86_64) | `.tar.gz` |
| macOS (Apple Silicon and Intel) | `.zip` |

The Mac package is signed and notarized by Apple. The Windows files are not signed, so Windows warns when you open a copy you downloaded by hand. You can check a download against the `SHA256SUMS` file on the same page.

**From source**, with Rust 1.89 or newer:

```sh
git clone https://github.com/0furkancolak/anthill-tasks
cd anthill-tasks
cargo install --locked --path .
```

## Quick start

Tasks are described in a file named `tasks.toml`. `anthill-tasks --init` writes a working example. On macOS and Linux it is this one:

```toml
[vars]
name = "world"

[tasks.greeting]
description = "Writes a greeting"
outputs = ["build/greeting.txt"]
vars = ["name"]
commands = ['mkdir -p build', 'echo "Hello, $name" > build/greeting.txt']

[tasks.show]
description = "Shows the greeting, every time"
inputs = ["build/greeting.txt"]
deps = ["greeting"]
always = true
commands = ["cat build/greeting.txt"]
```

```sh
anthill-tasks --init                   # write a sample tasks.toml
anthill-tasks                          # run everything that is not up to date
anthill-tasks show --set name=Ada      # the same task with another value
anthill-tasks --dry-run                # show what would run, and why
anthill-tasks --watch                  # run again on every change, Ctrl+C stops it
```

The commands run in `sh`, and in `cmd` on Windows, where the syntax is different. The records are kept in `.anthill-tasks` next to the tasks file, which git ignores without any setting. Your own outputs such as `build/` belong in your `.gitignore`.

## Limits

- **Only what a task lists is tracked.** Another file, an unlisted environment variable or a new compiler version does not make it run again.
- A task that reads the output of another one must name it in `deps`. A missing entry causes a warning only if `inputs` and `outputs` show it.
- Background processes are ended with their task, so a task cannot start a permanent server.
- Only one run at a time is possible in a directory, and `--watch` counts as one.
- The output cache is local. There is no remote cache.
- A short and predictable `env` value can be guessed from its hash in the records. On Windows, other users may be able to read the records if the project is outside your user folder.
- Paths are compared as they are written. `build/a` and `Build/A` are the same file on most Mac and Windows disks, but this is not noticed.
- **Nobody has used it by hand on Windows yet.** The tests run there on a Windows Server 2022 machine of GitHub. The Intel half of the Mac package ran with Rosetta, not on a real Intel Mac.

The [full list](docs/usage.md#limits) also names what was not tried on each system.

## Documentation

- [Usage](docs/usage.md): every option and task field, variables, included files, the output cache, Windows, JSON events, how it works and the full list of limits.
- [Changelog](CHANGELOG.md)
- [Security policy](SECURITY.md)

## Contributing

Bug reports and ideas are welcome as [issues](https://github.com/0furkancolak/anthill-tasks/issues). Before you send a change, please run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. Security problems do not belong in a public issue. [SECURITY.md](SECURITY.md) describes how to report them privately.

## Support

Anthill Tasks is free. If it helps you, you can support the work through [GitHub Sponsors](https://github.com/sponsors/nafrucom), and every feature stays free either way.

## Licence

[Apache-2.0](LICENSE). The licences of the included libraries are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Made by [Nafru](https://nafru.com). For anything else, use the [contact page](https://nafru.com/en/contact).
