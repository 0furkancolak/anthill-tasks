use super::*;

#[test]
fn counts_edits() {
    for (from, to, expected) in
        [("", "abc", 3), ("abc", "", 3), ("kitten", "sitting", 3), ("same", "same", 0)]
    {
        assert_eq!(edit_distance(from, to), expected, "{from} -> {to}");
    }
}

#[test]
fn suggests_only_close_names() {
    let names = ["build", "test", "lint"].map(String::from);
    assert_eq!(hint("biuld", names.iter()), ", did you mean 'build'?");
    assert_eq!(hint("buld", names.iter()), ", did you mean 'build'?");
    assert_eq!(hint("deploy", names.iter()), "");
}
