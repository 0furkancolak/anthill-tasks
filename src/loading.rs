//! Combines a tasks file with the files it includes into one set of tasks.
//!
//! Tasks of an included file get the name of the include as a prefix, and their paths become
//! relative to the main file.

use std::collections::BTreeMap;

use crate::config::{self, OutputCacheSettings, Task, Tasks, TasksFile};
use crate::error::Error;
use crate::{files, project_path, suggestion};

#[cfg(test)]
mod tests;

const NAME_SEPARATOR: char = ':';
const MAX_FILES: usize = 100;

pub type Variables = BTreeMap<String, String>;

pub struct Loaded {
    pub tasks: Tasks,
    /// Every file that was read, relative to the project.
    pub files: Vec<String>,
    pub output_cache: Option<OutputCacheSettings>,
}

struct Loader<'a> {
    read: &'a dyn Fn(&str) -> Result<String, Error>,
    settings: &'a Variables,
    declared: Variables,
    tasks: Tasks,
    files: Vec<String>,
}

/// Where the tasks of a file end up.
#[derive(Clone, Copy)]
struct Place<'a> {
    file: &'a str,
    name_prefix: &'a str,
    /// Files that led here, used to detect a file that includes itself.
    parents: &'a [&'a str],
}

/// `read` returns the text of a file relative to the project. `settings` come from `--set`.
pub fn load(
    main_file: &str,
    settings: &Variables,
    read: &dyn Fn(&str) -> Result<String, Error>,
) -> Result<Loaded, Error> {
    let mut loader =
        Loader { read, settings, declared: Variables::new(), tasks: Tasks::new(), files: Vec::new() };
    let place = Place { file: main_file, name_prefix: "", parents: &[] };
    let output_cache = loader.add(place, settings)?;
    if let Some(unknown) = settings.keys().find(|name| !loader.declared.contains_key(*name)) {
        let hint = suggestion::hint(unknown, loader.declared.keys());
        return Err(Error::new(format!("unknown variable '{unknown}'{hint}")));
    }
    config::validate_all(&loader.tasks)?;
    Ok(Loaded { tasks: loader.tasks, files: loader.files, output_cache })
}

impl Loader<'_> {
    /// `outer` holds the variables of the including file, which win over the defaults here.
    fn add(&mut self, place: Place<'_>, outer: &Variables) -> Result<Option<OutputCacheSettings>, Error> {
        if place.parents.contains(&place.file) {
            return Err(Error::new(format!("{} includes itself", place.file)));
        }
        if self.files.len() == MAX_FILES {
            return Err(Error::new(format!("more than {MAX_FILES} included files")));
        }
        self.files.push(place.file.to_owned());
        let text = (self.read)(place.file)?;
        let in_file = |error: Error| Error::new(format!("{}: {error}", place.file));
        let file = TasksFile::parse(&text).map_err(in_file)?;

        let mut variables = file.vars.clone();
        variables.extend(outer.iter().filter(|(name, _)| file.vars.contains_key(*name)).map(clone_pair));
        self.declared.extend(file.vars.iter().map(clone_pair));
        for (name, task) in file.tasks {
            self.add_task(place, &name, task, &variables).map_err(in_file)?;
        }
        // Settings from the command line also reach files whose parents do not know the variable.
        let mut inherited = self.settings.clone();
        inherited.extend(variables);
        for (name, included) in &file.include {
            self.include(place, name, included, &inherited).map_err(in_file)?;
        }
        Ok(file.output_cache)
    }

    fn add_task(
        &mut self,
        place: Place<'_>,
        name: &str,
        mut task: Task,
        variables: &Variables,
    ) -> Result<(), Error> {
        let directory = directory_of(place.file);
        for path in task.inputs.iter_mut().chain(&mut task.outputs) {
            *path = join(directory, path);
        }
        for dependency in &mut task.dependencies {
            *dependency = format!("{}{dependency}", place.name_prefix);
        }
        task.directory = directory.to_owned();
        task.resolve_variables(variables).map_err(|error| error.in_task(name))?;
        let full_name = format!("{}{name}", place.name_prefix);
        match self.tasks.insert(full_name.clone(), task) {
            None => Ok(()),
            Some(_) => Err(Error::new(format!("task '{full_name}' is defined twice"))),
        }
    }

    fn include(
        &mut self,
        place: Place<'_>,
        name: &str,
        included: &str,
        inherited: &Variables,
    ) -> Result<(), Error> {
        let file = join(directory_of(place.file), &project_path::normalize(included)?);
        if files::has_wildcard(directory_of(&file)) {
            return Err(Error::new(format!("the directory of '{included}' must not contain wildcards")));
        }
        let name_prefix = format!("{}{name}{NAME_SEPARATOR}", place.name_prefix);
        let parents = [place.parents, &[place.file]].concat();
        self.add(Place { file: &file, name_prefix: &name_prefix, parents: &parents }, inherited).map(|_| ())
    }
}

fn clone_pair((name, value): (&String, &String)) -> (String, String) {
    (name.clone(), value.clone())
}

fn directory_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(directory, _)| directory)
}

fn join(directory: &str, path: &str) -> String {
    match directory {
        "" => path.to_owned(),
        _ => format!("{directory}/{path}"),
    }
}
