use super::*;

fn parse_words(words: &[&str]) -> Result<Invocation, Error> {
    parse(words.iter().map(OsString::from))
}

fn run_options(words: &[&str]) -> RunOptions {
    match parse_words(words).unwrap() {
        Invocation::Run(options) => options,
        other => panic!("expected a run, got {other:?}"),
    }
}

#[test]
fn defaults_run_everything_in_the_default_file() {
    let options = run_options(&[]);
    assert_eq!(options.file, PathBuf::from("tasks.toml"));
    assert_eq!(options.mode, Mode::Execute);
    assert!(options.targets.is_empty());
}

#[test]
fn option_values_can_be_attached_or_separate() {
    for words in [["-j", "3"].as_slice(), &["-j3"], &["--jobs", "3"], &["--jobs=3"]] {
        assert_eq!(run_options(words).jobs.get(), 3, "{words:?}");
    }
}

#[test]
fn reads_targets_file_and_dry_run_together() {
    let options = run_options(&["build", "-n", "--file=other.toml", "test"]);
    assert_eq!(options.targets, ["build", "test"]);
    assert_eq!(options.file, PathBuf::from("other.toml"));
    assert_eq!(options.mode, Mode::DryRun);
}

#[test]
fn rejects_bad_usage() {
    for words in [
        ["-j", "0"].as_slice(),
        &["-j", "many"],
        &["-j"],
        &["--nope"],
        &["--dry-run=yes"],
        &["--graph=svg"],
        &["--completions", "tcsh"],
        &["--list", "--init"],
    ] {
        assert!(parse_words(words).is_err(), "{words:?}");
    }
}
