use super::*;
use crate::hashing::Hasher;
use crate::test_dir::TestDir;

fn names(files: Option<BTreeSet<String>>) -> Vec<String> {
    files.unwrap().into_iter().collect()
}

#[test]
fn expands_globs_to_visible_files_only() {
    let dir = TestDir::new();
    for file in ["src/a.c", "src/deep/b.c", "src/.hidden.c", "src/note.txt", ".anthill-tasks/x.c"] {
        dir.write(file, "");
    }
    let expand = |pattern| names(expand_input(dir.path(), pattern).unwrap());
    assert_eq!(expand("src/*.c"), ["src/a.c"]);
    assert_eq!(expand("src/**/*.c"), ["src/a.c", "src/deep/b.c"]);
    assert_eq!(expand("src/**"), ["src/a.c", "src/deep/b.c", "src/note.txt"]);
    assert_eq!(expand("**/.*/*"), [""; 0]);
}

#[test]
fn plain_paths_may_be_directories_or_look_like_patterns() {
    let dir = TestDir::new();
    dir.write("src/.hidden", "");
    dir.write("[id].txt", "");
    assert_eq!(names(expand_input(dir.path(), "src").unwrap()), ["src/.hidden"]);
    assert_eq!(names(expand_input(dir.path(), "[id].txt").unwrap()), ["[id].txt"]);
    assert_eq!(expand_input(dir.path(), "missing").unwrap(), None);
}

#[test]
fn window_settings_of_the_finder_are_not_part_of_a_directory() {
    let dir = TestDir::new();
    for file in ["src/a.c", "src/.DS_Store", "src/deep/.DS_Store"] {
        dir.write(file, "");
    }
    assert_eq!(names(expand_input(dir.path(), "src").unwrap()), ["src/a.c"]);
    assert_eq!(names(expand_input(dir.path(), "src/.DS_Store").unwrap()), ["src/.DS_Store"]);
}

#[test]
fn special_characters_in_the_project_directory_are_not_wildcards() {
    let dir = TestDir::new();
    // Windows allows no star in a name.
    let name = if cfg!(windows) { "odd[1]" } else { "odd[1]*" };
    dir.write(&format!("{name}/a.c"), "");
    let root = dir.path().join(name);
    assert_eq!(names(expand_input(&root, "*.c").unwrap()), ["a.c"]);
}

#[test]
fn output_hash_covers_names_and_contents() {
    let dir = TestDir::new();
    let hash = || Hasher::without_cache(dir.path()).hash_outputs(&["out".to_owned()]).unwrap();
    dir.write("out/a", "1");
    let original = hash();
    dir.write("out/a", "2");
    assert_ne!(hash(), original);
    fs::rename(dir.path().join("out/a"), dir.path().join("out/b")).unwrap();
    dir.write("out/b", "1");
    assert_ne!(hash(), original);
}

#[cfg(unix)]
#[test]
fn links_in_a_cycle_are_hashed_without_following_them() {
    let dir = TestDir::new();
    dir.write("out/file", "");
    std::os::unix::fs::symlink("..", dir.path().join("out/loop")).unwrap();
    assert!(Hasher::without_cache(dir.path()).hash_outputs(&["out".to_owned()]).is_ok());
}

#[test]
fn field_boundaries_change_the_hash() {
    assert_ne!(hash_fields(["ab"]), hash_fields(["a", "b"]));
}

#[test]
fn matches_a_known_sha256_value() {
    let dir = TestDir::new();
    dir.write("abc", "abc");
    let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(hash_path(&dir.path().join("abc")).unwrap(), expected);
}

#[test]
fn recognizes_patterns_that_refer_to_an_output() {
    for pattern in ["out", "out/a/b", "out/a/*.o", "out/a/**/x"] {
        assert!(reads_from(pattern, "out/a"), "{pattern}");
    }
    for pattern in ["out/ab", "other/*", "**/*.c", "out/a?", "out/*", "*"] {
        assert!(!reads_from(pattern, "out/a"), "{pattern}");
    }
}
