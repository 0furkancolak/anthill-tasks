# Anthill Tasks: usage

[Main page](../README.md) | [Türkçe](usage.tr.md)

## An example run

The [example](../example) directory of the repository has a small project to try. Its commands are written for `sh` and do not work on Windows, where you can start with `anthill-tasks --init`:

```toml
[tasks.header]
description = "Wraps the title in a heading"
inputs = ["title.txt"]
outputs = ["build/header.html"]
commands = ["mkdir -p build", "sed 's|.*|<h1>&</h1>|' title.txt > build/header.html"]

[tasks.body]
description = "Turns every page into a paragraph"
inputs = ["pages/**/*.txt"]
outputs = ["build/body.html"]
commands = ["mkdir -p build", "cat pages/*.txt | sed 's|.*|<p>&</p>|' > build/body.html"]
timeout_secs = 30

[tasks.footer]
description = "Writes the author, taken from SITE_AUTHOR"
outputs = ["build/footer.html"]
env = ["SITE_AUTHOR"]
commands = ["mkdir -p build", "echo \"<footer>${SITE_AUTHOR:-anonymous}</footer>\" > build/footer.html"]

[tasks.site]
description = "Joins the parts into one page"
inputs = ["build/header.html", "build/body.html", "build/footer.html"]
outputs = ["build/index.html"]
deps = ["header", "body", "footer"]
commands = ["cat build/header.html build/body.html build/footer.html > build/index.html"]

[tasks.check]
description = "Counts the lines of the page, every time"
inputs = ["build/index.html"]
deps = ["site"]
always = true
commands = ["wc -l build/index.html"]
```

```console
$ cd example
$ anthill-tasks --list
body    Turns every page into a paragraph
check   Counts the lines of the page, every time (needs site)
footer  Writes the author, taken from SITE_AUTHOR
header  Wraps the title in a heading
site    Joins the parts into one page (needs header, body, footer)

$ anthill-tasks
run   footer: no successful run recorded
run   header: no successful run recorded
run   body: no successful run recorded
done  footer (0.02 s)
done  header (0.02 s)
done  body (0.02 s)
run   site: no successful run recorded
done  site (0.01 s)
run   check: no successful run recorded
[check] 4 build/index.html
done  check (0.01 s)
5 ran, 0 skipped in 0.05 s
times: body 0.02 s, header 0.02 s, footer 0.02 s, site 0.01 s, check 0.01 s

$ echo "Third page" > pages/3.txt
$ anthill-tasks --dry-run
run    body    input added: pages/3.txt
skip   footer  up to date
skip   header  up to date
run    site    dependency changed: body
run    check   always runs; dependency changed: site
```

In a new project, `anthill-tasks --init` creates a working sample `tasks.toml`. It never overwrites an existing file.

### Options

| Usage | Meaning |
| --- | --- |
| `anthill-tasks` | All tasks |
| `anthill-tasks site` | Only `site` and what it depends on |
| `-n`, `--dry-run` | Explains without running or writing anything |
| `-w`, `--watch` | Runs again when inputs or the tasks file change, Ctrl+C ends it |
| `-l`, `--list` | Lists the tasks with their descriptions and dependencies |
| `--graph mermaid`, `--graph dot` | Prints the dependencies as the text of a diagram. Arrows go from a dependency to the task that waits for it |
| `--set NAME=VALUE` | Gives a variable of the tasks file another value, repeatable |
| `-k`, `--keep-going` | After a failure, goes on with tasks that do not depend on the failed one |
| `--force` | Runs even what is up to date. `--force site` forces only `site`, and its dependencies follow the usual rule. Without a name all tasks are forced |
| `--no-cache` | Does not use the hash cache and reads all files again |
| `--timings` | Shows the times of all tasks and the longest chain, which decides the total time |
| `--json` | Prints one JSON object per line instead of text |
| `--no-progress` | Does not show the live progress lines on a terminal |
| `--init` | Creates a sample tasks file |
| `--completions SHELL` | Prints the completion script for `bash`, `zsh` or `fish` |
| `-j N`, `--jobs N` | At most N tasks at the same time (default: number of processors) |
| `-f PATH`, `--file PATH` | The tasks file (default: `tasks.toml`) |

For a misspelled task, the closest name is suggested: `unknown task 'stie', did you mean 'site'?`

### Fields of a task

| Field | Meaning |
| --- | --- |
| `description` | One line that appears in the output of `--list` |
| `inputs` | Files, directories, or patterns with `*`, `?`, `[...]`, `**` |
| `outputs` | Files or directories that the task creates (plain paths, no patterns) |
| `deps` | Tasks that have to finish first |
| `commands` | Commands that run in order with `sh -c`, or `cmd /c` on Windows. If one fails, the next does not run |
| `env` | Names of environment variables whose change makes the task run again |
| `always` | With `true` the task runs every time |
| `timeout_secs` | Total time limit for all commands of the task (optional) |
| `retries` | How many more times a task that failed or ran out of time is tried. Every attempt starts from the beginning and gets the full `timeout_secs` again |
| `vars` | Names of the variables that the commands use, see [Variables](#variables) |
| `only` | `"macos"`, `"linux"`, `"windows"` or a list of them. On other platforms the task is skipped and the tasks that depend on it run |
| `interactive` | With `true` the commands use the terminal directly and no other task runs meanwhile |
| `verify_outputs` | With `true` an output that was changed by hand is noticed and the task runs again |
| `cache` | With `false` the outputs are not put in the [output cache](#output-cache) |

Paths are relative to the directory of the tasks file and cannot leave it. The commands run in that directory too. A task with nothing but `deps` can group other tasks.

### Variables

```toml
[vars]
mode = "debug"

[tasks.build]
inputs = ["src/**"]
outputs = ["build/app"]
vars = ["mode"]
commands = ['./compile.sh --mode "$mode" --output build/app']
```

`anthill-tasks build --set mode=release` runs this task with another value. The value is not inserted into the text of the command but passed as the environment variable `$mode`. The shell therefore does not run a `;` or `$(...)` inside it. Values with spaces need quotes, as in `"$mode"`.

When a value changes, only the tasks that name the variable in `vars` run again. A variable that a task does not name is undefined in its commands. An unknown name is an error.

### Windows

The commands are run by `cmd`, the shell of Windows itself, so the syntax is different:

```toml
[tasks.build]
inputs = ["src/**"]
outputs = ["build/app.exe"]
vars = ["mode"]
commands = ['if not exist build mkdir build', 'compile.cmd --mode "%mode%" --output build\app.exe']
```

- Variables are written `%mode%`. Because `cmd` itself inserts the value into the text of the command, a value with `"`, `%`, `&`, `|`, `<`, `>`, `^` or a line end is refused. The task fails and nothing runs. Values with parentheses need quotes, as in `"%mode%"`. An undefined variable stays as `%mode%`.
- `cmd` reads only the first line, so every command has to be a single line. Several lines are an error.
- To use the same tasks file on every system, you can write tasks for one system with `only`, or call the `sh` program that comes with Git, as in `sh build.sh`.
- `inputs` and `outputs` can use `/` and `\`. The program always shows paths with `/`.

### Other tasks files

```toml
[include]
web = "web/tasks.toml"

[tasks.release]
deps = ["web:build"]
commands = ["./release.sh"]
```

The tasks of an included file get names with a prefix, such as `web:build`. Their paths and commands are relative to their own directory, so the same file also works alone inside `web/`. If both files have a variable with the same name, the value of the including file counts, or the one given with `--set`. Tasks of an included file can depend on each other but not on those of the file above.

### Output cache

```toml
[output_cache]
max_mb = 500
```

If the main tasks file has this section, the outputs of the tasks are kept in `.anthill-tasks/outputs`. When the inputs return to a state seen before (by switching a branch, for example) or an output is deleted, the commands do not run. The output is copied back, and the line starts with `cache`. When the limit is exceeded, the entries that were not used for the longest time are removed. Tasks with `always` and those forced with `--force` are not taken from the cache.

Restoring never deletes a file. If the output directory has a file that the cache does not know, the task runs instead of being restored. What a task does besides its outputs, such as uploading to a server, is not repeated when it is restored. Such tasks can have `cache = false`.

### Watching

`--watch` first runs as usual and then watches the inputs of the selected tasks and the tasks files. When a change has settled, a new round starts. A failed task or a broken tasks file does not end it. It waits for you to correct the mistake. The outputs of tasks are not watched, so it does not trigger itself. `--force` counts only in the first round.

### Live progress

If a run takes longer than 0.3 seconds, the running tasks appear at the bottom of the terminal and disappear when they finish:

```text
run   assets: no successful run recorded
run   build: no successful run recorded
[build] compiling
0/3 done, 2 running  1.40 s
  assets  1.40 s
  build  1.40 s
```

It is not shown when the output does not go to a terminal, or with `--json` or `--no-progress`.

### JSON events

With `--json`, every line is an object with an `event` field:

| `event` | Fields |
| --- | --- |
| `task_started` | `task`, `reasons` |
| `output` | `task`, `line` |
| `task_retried` | `task`, `error`, `attempt`, `attempts` |
| `task_finished` | `task`, `seconds` |
| `task_failed` | `task`, `error`, `seconds` |
| `task_skipped`, `task_restored` | `task`, `reason` |
| `run_finished` | `ran`, `skipped`, `restored`, `failed`, `not_finished`, `times`, `critical_path`, `seconds`, `interrupted_by` |
| `warning`, `error` | `message` |
| `task_planned` (`--dry-run`) | `task`, `verdict`, `explanation` |
| `task_listed` (`--list`) | `task`, `description`, `needs`, `only` |
| `watching`, `files_changed` (`--watch`) | `files` |

Errors found before any task starts, such as a broken tasks file, are written to stderr as plain text and the exit code is 2. `--graph`, `--init` and `--completions` always print their own text.

### Shell completion

Options and the names of the tasks in the current directory are completed.

- **zsh** (the default on macOS): in `~/.zshrc`, after the `compinit` line, `source <(anthill-tasks --completions zsh)`
- **bash:** in `~/.bashrc`, `eval "$(anthill-tasks --completions bash)"`. The Terminal app of macOS reads `~/.bash_profile` for bash, so the line belongs there. The bash 3.2 that comes with macOS is enough.
- **fish:** `anthill-tasks --completions fish > ~/.config/fish/completions/anthill-tasks.fish`

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Everything is up to date, or `--dry-run` saw no obstacle |
| 1 | A task failed, or `--dry-run` saw that one would fail |
| 2 | Wrong usage, a broken tasks file or an error with the file of records |
| 129, 130, 131, 143 | Stopped by SIGHUP, SIGINT (Ctrl+C), SIGQUIT or SIGTERM |
| 130, 149 (Windows) | Stopped by Ctrl+C or Ctrl+Break |

## Installing from an archive

On macOS, `brew install 0furkancolak/tap/anthill-tasks` installs the program. On Windows, the `-setup.exe` or Scoop does. For Linux there is also a `.tar.gz`. After unpacking it, copy the program to a directory on your `PATH`:

```sh
mkdir -p ~/.local/bin
cp anthill-tasks-*/anthill-tasks ~/.local/bin/
```

## How it works

1. The file is read and validated. An unknown field, an unknown dependency, a cycle and overlapping outputs of two tasks are errors.
2. When it is a task's turn, the SHA-256 hash of its commands, input files, `env` and `vars` values and dependencies is taken and compared with the record of the last successful run. If only the date of a file changed and its content did not, the task is skipped.
3. If there is a difference or an output is missing, the old record of the task is **deleted first**, and then the commands run. The new record is written only when all commands succeeded and the outputs exist. A task that failed, ran out of time or was interrupted therefore never counts as up to date.
4. When a task fails, no new one is started unless `--keep-going` was given. Those that are running are finished, and the successful ones are recorded.

The records are in `.anthill-tasks/state.toml` next to the tasks file. The directory gets a `.gitignore` that contains `*`, so git and file watchers that respect `.gitignore` do not see it. A `.gitignore` that you wrote yourself is not changed. If you delete the directory, every task runs once more.

This does not cover the outputs of your tasks (such as `dist/` and `build/`). You have to add them to the `.gitignore` of your project. Otherwise every output can start a new run when you use the program together with a file watcher.

**Dependencies.** If the input or command of a dependency changes, the tasks that depend on it run too. If a dependency only creates a deleted output again and the result is the same, the dependent tasks are skipped. Because the result is not known in advance, `--dry-run` prints `maybe` in this case. A task whose input cannot be found is shown with `error`, and a task that depends on it and will not get its turn with `block`.

**Hash cache.** To avoid reading every file again in large projects, hashes are kept in `.anthill-tasks/hashes`. A stored value is used only if the size, the times of change (mtime and ctime) and the inode number of the file are the same. Files that changed within the last 3 seconds are not cached, so quick changes within the same second are not missed. Times measured in a project that is up to date (Linux, files in memory, median of 7 runs):

| Input | Without the cache | With the cache |
| --- | --- | --- |
| One file of 500 MB | 0.345 s | 0.002 s |
| 20,000 files of 4 KB | 0.219 s | 0.094 s |

**Environment variables.** The values in `env` are not printed, only their SHA-256 hashes enter the records, and only the owner can read the file of records. An undefined variable and an empty one count as different. If a command of the task prints the value, the program does not hide it.

**Warning about missing `deps`.** If a task reads the output of another one but does not name it in `deps`, directly or indirectly, a warning is printed. It does not stop the run.

**Processes.** Every command runs in its own process group. When the time is up or Ctrl+C arrives, the group receives SIGTERM, and after 2 seconds SIGKILL if anything is still alive. When a command ends normally, the processes it left behind are closed too, so a task cannot start a permanent server. On Windows a job object takes the place of the process group: the group receives Ctrl+Break instead of SIGTERM, and after 2 seconds all remaining processes are ended. An interactive task is ended without waiting.

**Output.** Everything a task prints, including its error output (stderr), goes to **stdout** in the order it was written, with the name of the task in front. Only errors and warnings of the program itself go to stderr. With two separate streams the order of the lines could not be kept.

**Interactive tasks.** A task with `interactive = true` runs alone, after the other tasks that are ready have finished, and uses the keyboard, colours and screen directly. Its output has no task name in front. Ctrl+C goes only to the task, which then counts as failed. Ctrl+Z does not suspend the task.

**Changed outputs.** `verify_outputs = true` also calculates the hash of the outputs at every check. Records written before this version may have no hash of the outputs. In that case the task runs once more.

## Limits

- On macOS it was tried only on macOS 27.3, Apple M4: all tests, the example project in this document, `--init` and `--watch`, no process left after Ctrl+C, SIGTERM and a closed terminal, an interactive task that opens `vi`, the live progress, and completion in zsh, bash 3.2 and bash 5.3. Completion in fish and older versions of macOS were **not tried**. The Intel half of the Mac package was only started with Rosetta, never used on a real Intel Mac.
- On Windows the tests run on a Windows Server 2022 machine of GitHub, and nobody has used it by hand. The live progress in a real console window, an interactive task that reads the keyboard and closing the window were **not tried** there.
- On Windows, outputs that contain links are not cached. The task gives a warning and runs as usual. There is no permission for executable files, so only the read-only mark is stored. There is no completion script for PowerShell.
- On Windows, the directory `.anthill-tasks` takes the permissions of the project directory. If the project is outside your user folder, other users of the computer may be able to read the records.
- On Windows, characters such as Turkish letters in task output that is not UTF-8 appear as `�`. You can put `chcp 65001 >nul &&` in front of such commands.
- Disks on macOS and Windows usually do not tell upper and lower case apart, but the program compares paths as they are written. `build/a` and `Build/A` are the same file, yet they are not noticed as overlapping outputs or as a missing `deps` entry. Patterns tell upper and lower case apart too. Write a path the same way everywhere.
- Letters such as `ü` can be stored in a file name as one or two characters (NFC or NFD). For plain paths macOS takes both as the same. In patterns only the form that was typed matches, and the other file is silently not tracked. You can write the directory of such files as a plain path instead of a pattern.
- Environment variables not listed in `env`, the version of the compiler and files not listed in `inputs` are not tracked. The task does not run again when they change.
- Without `verify_outputs`, only the existence of an output is checked. The task that creates an output changed by hand does not run again, but the tasks that depend on it do.
- The output cache works only on this computer, and there is no remote cache. If something changed that `inputs`, `env` and `vars` do not list, an old output can come back. Empty directories are not stored.
- `vars` can be used only in commands, not in the paths of `inputs` and `outputs`. Their values are not secret. Use `env` for secret values.
- An included file cannot be outside the project directory, and at most 100 files are read. `[output_cache]` in an included file is ignored.
- `--watch` does not use the notifications of the operating system. It looks at the files at intervals between 0.2 and 5 seconds, depending on the size of the project. While it is open, no second run is possible in the same directory. `env` variables are not watched.
- There is no pause between the attempts of `retries`, and a half-finished output is not cleaned up.
- While the live progress is on, colours and cursor movements in task output are removed. If the terminal does not report the cursor position, no progress is shown.
- The longest chain is calculated only from the tasks that really ran.
- A task without inputs is also skipped once it has succeeded. If it has to run every time, write `always = true`.
- If a task reads the output of another task, you also have to write that task in `deps`. The warning about a missing dependency looks only at `inputs` and `outputs` and does not know which files the commands really read.
- A task that changes its own input runs once more the next time.
- `.DS_Store` files in a directory that is an input or output are ignored, because Finder creates them when a directory is opened.
- Patterns do not match hidden files (such as `.env`). You can write their names. A pattern that matches no file is not an error, a plain path that does not exist is.
- For a symbolic link to a directory, only the path of the target is tracked and not its content. Files whose names are not UTF-8 are not supported.
- While a very large file is being read, Ctrl+C takes effect when the reading is done.
- The hash cache trusts the times of the file system. On a network drive with a slow clock, or when the system clock is set back, a change can be missed. You can use `--no-cache` there.
- A short and predictable `env` value can be found by trying values against its hash in the records.
- If the program itself is killed with SIGKILL, running commands cannot be ended (on Windows they are). Processes that leave the group with `setsid` cannot be ended either.
- SIGHUP stops the run even under `nohup`.
- Commands that are not `interactive` have no input, and their output goes to a pipe and not to a terminal. Commands that ask questions do not work, and some tools use no colours.
- The stdout and stderr of tasks cannot be told apart. If you need this, you can redirect inside the command, for example with `2> error.log`.
- Only one run at a time is possible in a directory. A second one fails.
- A tasks file can have at most 1 MiB and 1000 tasks.
