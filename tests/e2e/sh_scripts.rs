//! Lets the tests share their commands between `sh` and `cmd`: on Windows each command becomes a
//! script, and the tasks file starts it with the `sh` of Git. `cmd_tasks.rs` tests commands of `cmd`.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use toml::{Table, Value};

/// Outside the project, where no input pattern can match the scripts.
pub fn directory(project: &Path) -> PathBuf {
    project.with_extension("scripts")
}

/// Files that are broken on purpose stay as they are.
pub fn with_scripts(tasks: &str, directory: &Path) -> String {
    let Ok(mut file) = tasks.parse::<Table>() else { return tasks.to_owned() };
    let Some(Value::Table(entries)) = file.get_mut("tasks") else { return tasks.to_owned() };
    for (_, task) in entries.iter_mut() {
        let commands = task.get_mut("commands").and_then(Value::as_array_mut);
        for command in commands.into_iter().flatten() {
            *command = as_script(command.as_str().unwrap(), directory).into();
        }
    }
    file.to_string()
}

/// The name depends on the text, so that a changed command also changes the tasks file.
fn as_script(command: &str, directory: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    command.hash(&mut hasher);
    let script = directory.join(format!("{:x}.sh", hasher.finish()));
    fs::create_dir_all(directory).unwrap();
    fs::write(&script, command).unwrap();
    format!("sh \"{}\"", script.display())
}
