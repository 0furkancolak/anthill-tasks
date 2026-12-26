#[cfg(windows)]
mod cmd_tasks;
mod common;
mod completions;
mod composition;
mod failures;
mod hash_cache;
mod helpers;
mod options;
mod output_cache;
mod parallel;
mod reports;
#[cfg(windows)]
mod sh_scripts;
mod skipping;
mod task_settings;
#[cfg(unix)]
mod terminal;
mod undeclared;
mod watch;
