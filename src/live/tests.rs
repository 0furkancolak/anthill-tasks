use super::*;

#[test]
fn removes_everything_that_controls_the_terminal() {
    for (line, expected) in [
        ("plain ş 漢", "plain ş 漢"),
        ("\x1b[1;31mred\x1b[0m end", "red end"),
        ("\x1b]0;title\x07text", "text"),
        ("\x1b]8;;http://x\x1b\\link\x1b]8;;\x1b\\", "link"),
        ("10%\r20%\r30%\r", "30%"),
        ("a\tb\x08\x1b", "a    b"),
    ] {
        assert_eq!(printable(line), expected, "{line:?}");
    }
}

#[test]
fn wraps_by_width_on_the_screen() {
    assert_eq!(wrap("abcde", 2), ["ab", "cd", "e"]);
    assert_eq!(wrap("漢字x", 3), ["漢", "字x"]);
    assert_eq!(wrap("", 3), [""]);
}

#[test]
fn counts_the_tasks_that_do_not_fit() {
    let mut progress = Progress::new(5);
    for name in ["a", "b", "c"] {
        progress.start(name);
    }
    progress.finish("b");
    progress.start("d");
    let rows = progress.rows(3);
    assert!(rows[0].starts_with("1/5 done, 3 running  "), "{rows:?}");
    assert!(rows[1].starts_with("  a  "), "{rows:?}");
    assert_eq!(rows[2], "  and 2 more");
    assert_eq!(progress.rows(4).len(), 4);
}
