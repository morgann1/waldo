use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

mod common;

const MANIFEST: &str = r#"# Keep this comment.

[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://example.invalid"
realm = "shared"

[dependencies]
Promise = "evaera/promise@4.0.0"
Roact = "roblox/roact@1.4.4"

[dev-dependencies]
TestEZ = "roblox/testez@0.4.1"
"#;

fn project() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("wally.toml"), MANIFEST).unwrap();
    dir
}

fn waldo(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_waldo"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn manifest(root: &Path) -> String {
    fs::read_to_string(root.join("wally.toml")).unwrap()
}

#[test]
fn version_is_reported() {
    let dir = project();
    let output = waldo(dir.path(), &["--version"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("waldo"), "{}", stdout(&output));
}

#[test]
fn a_directory_without_a_manifest_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let output = waldo(dir.path(), &["remove", "roblox/roact"]);

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("not a Wally project"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_package_without_a_scope_is_refused() {
    let dir = project();
    let output = waldo(dir.path(), &["add", "roact"]);

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("SCOPE/NAME"),
        "{}",
        stderr(&output)
    );
    assert_eq!(manifest(dir.path()), MANIFEST);
}

#[test]
fn an_alias_luau_cannot_require_is_refused_before_the_index_is_touched() {
    let dir = project();
    let output = waldo(dir.path(), &["add", "roblox/roact", "-A", "my package"]);

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("not allowed in a Luau name"),
        "{}",
        stderr(&output)
    );
    assert_eq!(manifest(dir.path()), MANIFEST);
}

#[test]
fn server_and_dev_together_are_refused() {
    let dir = project();
    let output = waldo(dir.path(), &["add", "roblox/roact", "-S", "-D"]);

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("cannot be used with"),
        "{}",
        stderr(&output)
    );
    assert_eq!(manifest(dir.path()), MANIFEST);
}

#[test]
fn remove_rewrites_the_manifest_and_says_so() {
    let dir = project();
    let output = waldo(dir.path(), &["remove", "roblox/roact"]);

    assert!(output.status.success());
    assert!(
        stdout(&output).contains("removed Roact from [dependencies]"),
        "{}",
        stdout(&output)
    );

    let after = manifest(dir.path());
    assert!(!after.contains("Roact"));
    assert!(after.contains("# Keep this comment."));
    assert!(after.contains(r#"Promise = "evaera/promise@4.0.0""#));
}

#[test]
fn remove_drops_a_section_it_empties() {
    let dir = project();
    let output = waldo(dir.path(), &["remove", "-D", "roblox/testez"]);

    assert!(output.status.success());
    assert!(
        stdout(&output).contains("was left empty, so it went too"),
        "{}",
        stdout(&output)
    );
    assert!(!manifest(dir.path()).contains("dev-dependencies"));
}

#[test]
fn removing_what_is_absent_succeeds_and_changes_nothing() {
    let dir = project();
    let output = waldo(dir.path(), &["remove", "sleitnick/knit"]);

    assert!(output.status.success());
    assert!(
        stdout(&output).contains("is not in [dependencies]"),
        "{}",
        stdout(&output)
    );
    assert_eq!(manifest(dir.path()), MANIFEST);
}

#[test]
fn list_prints_every_section_and_leaves_the_file_alone() {
    let dir = project();
    let output = waldo(dir.path(), &["list"]);

    assert!(output.status.success());
    assert_eq!(
        stdout(&output).replace("\r\n", "\n"),
        "\
[dependencies]
  Promise  evaera/promise@4.0.0
  Roact    roblox/roact@1.4.4

[dev-dependencies]
  TestEZ  roblox/testez@0.4.1
"
    );
    assert_eq!(manifest(dir.path()), MANIFEST);
}

#[test]
fn list_needs_a_manifest_like_everything_else() {
    let dir = tempfile::tempdir().unwrap();
    let output = waldo(dir.path(), &["list"]);

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("not a Wally project"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn list_does_not_reach_for_the_index() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("wally.toml"),
        MANIFEST.replace("https://example.invalid", "not a url at all"),
    )
    .unwrap();

    let output = waldo(dir.path(), &["list"]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("Roact"), "{}", stdout(&output));
}

#[test]
fn remove_targets_only_the_section_it_was_given() {
    let dir = project();
    let output = waldo(dir.path(), &["remove", "-S", "roblox/roact"]);

    assert!(output.status.success());
    assert!(
        stdout(&output).contains("is not in [server-dependencies]"),
        "{}",
        stdout(&output)
    );
    assert_eq!(manifest(dir.path()), MANIFEST);
}
