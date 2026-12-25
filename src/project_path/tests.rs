use super::*;

#[test]
fn normalizes_equivalent_spellings() {
    assert_eq!(normalize("./src//lib/").unwrap(), "src/lib");
    assert_eq!(normalize("src/**/*.rs").unwrap(), "src/**/*.rs");
}

#[test]
fn rejects_paths_outside_the_project() {
    for path in ["", ".", "/etc/passwd", "../other", "src/../../other", ".anthill-tasks/state.toml"] {
        assert!(normalize(path).is_err(), "{path:?}");
    }
}

#[test]
fn containment_respects_path_boundaries() {
    assert!(is_within("build", "build"));
    assert!(is_within("build/app", "build"));
    assert!(!is_within("builder/app", "build"));
    assert!(overlaps("build", "build/app"));
}
