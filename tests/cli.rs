//! End-to-end tests of the built program.
//!
//! @ref LLP 0000.008#inline-unit-tests — only what a unit test cannot see

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// Runs the program in `folder`, with none of the caller's settings.
fn read_it(folder: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_read-it"));
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("READ_IT_") {
            command.env_remove(name);
        }
    }
    command
        .args(args)
        .current_dir(folder)
        .env("XDG_CONFIG_HOME", folder)
        .env("APPDATA", folder)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// Asserts that a run failed with `code`, printing only an error that contains `text`.
fn assert_fails(output: &Output, code: i32, text: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(code), "{stderr}");
    assert!(
        stderr.starts_with("error: ") && stderr.contains(text),
        "{stderr}"
    );
    assert!(output.stdout.is_empty());
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn the_version_goes_to_stdout() {
    let output = read_it(Path::new("."), &["--version"]);
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        format!("read-it {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn a_usage_error_exits_with_2() {
    assert_fails(&read_it(Path::new("."), &["--nope"]), 2, "--nope");
}

#[test]
fn every_command_says_it_is_not_built() {
    for args in [
        &["setup"][..],
        &["add", "x", "--kind=ocr", "--provider=p", "--model=m"],
        &["list"],
        &["remove", "x"],
        &["refresh"],
    ] {
        let text = format!("`read-it {}` is not built yet", args[0]);
        assert_fails(&read_it(Path::new("."), args), 1, &text);
    }
}

#[test]
fn a_run_checks_everything_and_writes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path();
    fs::write(path.join("paper.pdf"), "%PDF-1.7").unwrap();
    assert_fails(&read_it(path, &["paper.pdf"]), 1, "not built yet");
    assert_fails(
        &read_it(path, &["--quiet", "paper.pdf"]),
        1,
        "not built yet",
    );
    assert_fails(
        &read_it(path, &["--max-cost=0", "paper.pdf"]),
        2,
        "--max-cost",
    );
    assert_fails(&read_it(path, &["missing.pdf"]), 1, "missing.pdf");
    assert_eq!(names(path), ["paper.pdf"]);

    fs::write(path.join("paper.md"), "mine").unwrap();
    assert_fails(&read_it(path, &["paper.pdf"]), 1, "--force");
    assert_eq!(fs::read_to_string(path.join("paper.md")).unwrap(), "mine");
}

#[test]
fn the_configuration_file_is_read() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("read-it")).unwrap();
    fs::write(
        folder.path().join("read-it/config.toml"),
        "version = 1\nbitrate = 1",
    )
    .unwrap();
    assert_fails(&read_it(folder.path(), &["paper.pdf"]), 1, "bitrate");
}
