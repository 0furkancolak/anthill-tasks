use super::*;

fn load_files(files: &[(&str, &str)], settings: &[(&str, &str)]) -> Result<Loaded, Error> {
    let read = |path: &str| {
        let found = files.iter().find(|(name, _)| *name == path);
        found.map(|(_, text)| text.to_string()).ok_or_else(|| Error::new(format!("no {path}")))
    };
    let settings = settings.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
    load("tasks.toml", &settings, &read)
}

#[test]
fn prefixes_names_and_paths_of_included_tasks() {
    let main = "[include]\nweb = 'web/t.toml'\n[tasks.a]\ndeps = ['web:b']";
    let web = "[tasks.b]\ndeps=['c']\ninputs=['src/*']\noutputs=['out']\n[tasks.c]\ncommands=['x']";
    let loaded = load_files(&[("tasks.toml", main), ("web/t.toml", web)], &[]).unwrap();
    let task = &loaded.tasks["web:b"];
    assert_eq!((&task.inputs[0][..], &task.outputs[0][..]), ("web/src/*", "web/out"));
    assert_eq!((&task.dependencies[0][..], &task.directory[..]), ("web:c", "web"));
    assert_eq!(loaded.files, ["tasks.toml", "web/t.toml"]);
}

#[test]
fn outer_variables_win_and_settings_win_over_both() {
    let main = "[vars]\nx = 'main'\n[include]\nweb = 'web/t.toml'";
    let web = "[vars]\nx = 'web'\ny = 'web'\n[tasks.b]\nvars = ['x', 'y']\ncommands = ['c']";
    let files = [("tasks.toml", main), ("web/t.toml", web)];
    let value = |settings: &[(&str, &str)], name: &str| {
        load_files(&files, settings).unwrap().tasks["web:b"].variables[name].clone().unwrap()
    };
    assert_eq!((value(&[], "x"), value(&[], "y")), ("main".to_owned(), "web".to_owned()));
    assert_eq!(
        (value(&[("x", "set")], "x"), value(&[("y", "set")], "y")),
        ("set".to_owned(), "set".to_owned())
    );
}

#[test]
fn rejects_name_clashes_and_shared_outputs_between_files() {
    let web = "[tasks.b]\ncommands=['x']\noutputs=['out']";
    let clash = "[include]\nweb = 'web/t.toml'\n[tasks.\"web:b\"]\ncommands=['x']";
    let shared = "[include]\nweb = 'web/t.toml'\n[tasks.a]\ncommands=['x']\noutputs=['web/out/x']";
    for (main, message) in [(clash, "'web:b' is defined twice"), (shared, "overlapping outputs")] {
        let error = load_files(&[("tasks.toml", main), ("web/t.toml", web)], &[]).err().unwrap().to_string();
        assert!(error.contains(message), "{error}");
    }
}
