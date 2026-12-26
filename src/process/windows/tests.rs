use super::*;

fn output_of(text: &str, value: &str) -> io::Result<String> {
    let variables = [("mode".to_owned(), Some(value.to_owned()))].into();
    let output = shell(text, &variables)?.output()?;
    Ok(String::from_utf8(output.stdout).unwrap())
}

#[test]
fn quotes_and_variables_reach_the_command_unchanged() {
    let text = r#"echo "a b" 'c' %mode%&& echo "last""#;
    assert_eq!(output_of(text, "x (1)").unwrap(), "\"a b\" 'c' x (1)\r\n\"last\"\r\n");
}

#[test]
fn values_that_cmd_could_run_are_refused_without_repeating_them() {
    for value in ["x & echo secret", "x\" | more", "%PATH%", "a\nb", "^", "<in", ">out"] {
        let error = output_of("echo %mode%", value).unwrap_err().to_string();
        assert!(error.contains("the value of 'mode'") && !error.contains("secret"), "{error}");
    }
}

#[test]
fn a_second_line_is_refused_instead_of_being_ignored() {
    assert!(output_of("echo 1\necho 2", "").unwrap_err().to_string().contains("single line"));
    assert_eq!(output_of("echo 1\n", "").unwrap(), "1\r\n");
}

#[test]
fn output_lines_become_valid_text() {
    assert_eq!(&*printable(b"plain\r"), b"plain");
    assert_eq!(&*printable(b"\xffx"), "\u{fffd}x".as_bytes());
}
