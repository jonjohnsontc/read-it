//! End-to-end tests of the built program.
//!
//! @ref LLP 0000.008#inline-unit-tests — only what a unit test cannot see

use std::process::Command;

#[test]
fn the_version_goes_to_stdout() {
    let output = Command::new(env!("CARGO_BIN_EXE_read-it"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        format!("read-it {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
    assert!(output.stderr.is_empty());
}
