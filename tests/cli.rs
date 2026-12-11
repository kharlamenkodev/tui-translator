//! Black-box tests of the compiled `tran` CLI.

#[test]
fn prints_usage_and_exits_2_without_arguments() {
    let output = assert_cmd::Command::cargo_bin("tran")
        .expect("tran binary is built for integration tests")
        .assert()
        .failure()
        .code(2)
        .stderr("usage: tran <text>\n");
    assert!(output.get_output().stdout.is_empty());
}
