use std::process::Command;

#[test]
fn check_is_opt_in_and_success_does_not_execute_output() {
    let result = Command::new(env!("CARGO_BIN_EXE_al"))
        .args(["check", "examples/hello.al"])
        .output()
        .unwrap();
    assert!(result.status.success());
    let summary = String::from_utf8(result.stdout).unwrap();
    assert!(summary.contains("Syntax OK"));
    assert!(summary.contains("OUTPUT message"));
    assert!(!summary.contains("Xin chao Hai Dat"));
}

#[test]
fn lexer_and_parser_report_different_results_for_valid_tokens() {
    let file = "tests/fixtures/missing-colon.al";
    let lex = Command::new(env!("CARGO_BIN_EXE_al"))
        .arg(file)
        .output()
        .unwrap();
    assert!(lex.status.success());
    assert!(
        String::from_utf8(lex.stdout)
            .unwrap()
            .contains("IDENTIFIER(TEXT)")
    );
    let check = Command::new(env!("CARGO_BIN_EXE_al"))
        .args(["check", file])
        .output()
        .unwrap();
    assert_eq!(check.status.code(), Some(1));
    assert!(check.stdout.is_empty());
    let message = String::from_utf8(check.stderr).unwrap();
    assert!(message.contains("error[AL2004]"));
    assert!(message.contains("--> 4:13"), "{message}");
}

#[test]
fn missing_input_is_a_usage_error() {
    let result = Command::new(env!("CARGO_BIN_EXE_al"))
        .arg("check")
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
}
