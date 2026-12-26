use super::*;

fn parse(text: &str) -> Result<Tasks, Error> {
    loading::load("tasks.toml", &BTreeMap::new(), &|_| Ok(text.to_owned())).map(|loaded| loaded.tasks)
}

fn error_of(text: &str) -> String {
    parse(text).unwrap_err().to_string()
}

#[test]
fn reads_every_field() {
    let tasks = parse(
        r#"
        [tasks.gen]
        commands = ["true"]
        [tasks.build]
        inputs = ["./src/*.c"]
        outputs = ["app"]
        deps = ["gen"]
        commands = ["cc", "strip"]
        timeout_secs = 5
        "#,
    )
    .unwrap();
    let build = &tasks["build"];
    assert_eq!(build.inputs, ["src/*.c"]);
    assert_eq!(build.outputs, ["app"]);
    assert_eq!(build.dependencies, ["gen"]);
    assert_eq!(build.commands, ["cc", "strip"]);
    assert_eq!(build.timeout(), Some(Duration::from_secs(5)));
}

#[test]
fn rejects_malformed_files() {
    assert!(error_of("[tasks.a").contains("line 1"));
    assert!(error_of("[tasks]").contains("expected 1 to"));
    assert!(error_of("[tasks.a]\ncommand = 'x'").contains("unknown field `command`"));
    assert!(error_of("[tasks.a]\ncommands = 'x'").contains("expected a sequence"));
}

#[test]
fn rejects_invalid_tasks_by_name() {
    assert!(error_of("[tasks.a]").contains("task 'a': needs at least one"));
    assert!(error_of("[tasks.a]\ncommands=['x']\ntimeout_secs=0").contains("task 'a': timeout_secs"));
    assert!(error_of("[tasks.a]\ncommands=['x']\noutputs=['../b']").contains("task 'a': path '../b'"));
    assert!(error_of("[tasks.a]\ncommands=['x']\ninputs=['a***']").contains("task 'a': input pattern"));
    assert!(error_of("[tasks.a]\ncommands=['x']\ndescription=\"a\\nb\"").contains("single line"));
    assert!(error_of("[tasks.\"a b\"]\ncommands=['x']").contains("\"a b\""));
}

#[test]
fn rejects_outputs_shared_by_two_tasks() {
    let message =
        error_of("[tasks.a]\ncommands=['x']\noutputs=['out']\n[tasks.b]\ncommands=['x']\noutputs=['out/b']");
    assert!(message.contains("'a' and 'b' have overlapping outputs"), "{message}");
}

#[test]
fn a_value_written_into_env_is_rejected_without_repeating_it() {
    let message = error_of("[tasks.a]\ncommands=['x']\nenv=['TOKEN=secret']");
    assert!(message.contains("'TOKEN' must be written without a value"), "{message}");
    assert!(!message.contains("secret"), "{message}");
}

#[test]
fn rejects_unusable_variables() {
    assert!(error_of("[vars]\n'a-b' = 'x'").contains("variable name \"a-b\""));
    let task = |vars: &str| format!("[vars]\nmode = 'x'\n[tasks.a]\ncommands = ['x']\n{vars}");
    assert!(
        error_of(&task("vars = ['mod']")).contains("task 'a': unknown variable 'mod', did you mean 'mode'?")
    );
    assert!(error_of(&task("vars = ['mode']\nenv = ['mode']")).contains("both 'env' and 'vars'"));
}

#[test]
fn rejects_settings_out_of_range() {
    let task = |setting: &str| error_of(&format!("[tasks.a]\ncommands = ['x']\n{setting}"));
    assert!(task("retries = 101").contains("task 'a': retries must be"));
    for only in ["'freebsd'", "[]", "['linux', 'beos']"] {
        assert!(
            task(&format!("only = {only}")).contains("only must name one or more of: linux, macos, windows")
        );
    }
    assert!(error_of("[output_cache]\nmax_mb = 0").contains("max_mb must be from 1"));
}
