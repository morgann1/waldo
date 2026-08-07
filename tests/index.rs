use std::fs;
use std::path::Path;
use std::process::Command;

use libwally::manifest::Manifest;
use libwally::package_index::PackageIndex;
use tempfile::TempDir;
use url::Url;
use waldo::registry;

mod common;
use common::name;

fn entry(package: &str, version: &str, realm: &str) -> String {
    let source = format!(
        r#"
[package]
name = "{package}"
version = "{version}"
registry = "https://example.invalid"
realm = "{realm}"
"#
    );

    let manifest = Manifest::from_slice(source.as_bytes()).unwrap();
    serde_json::to_string(&manifest).unwrap()
}

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(root)
        .args(args)
        .status()
        .expect("git should be on PATH");

    assert!(status.success(), "git {args:?} failed");
}

/// Builds a throwaway Wally index as a real git repository, so `PackageIndex`
/// clones it the way it clones the live one. Nothing here touches the network.
fn index() -> (TempDir, Url) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    fs::create_dir(root.join("roblox")).unwrap();
    fs::write(
        root.join("roblox/roact"),
        format!(
            "{}\n{}\n",
            entry("roblox/roact", "1.4.4", "shared"),
            entry("roblox/roact", "1.5.0", "shared"),
        ),
    )
    .unwrap();
    fs::write(
        root.join("roblox/datastore"),
        format!("{}\n", entry("roblox/datastore", "2.1.0", "server")),
    )
    .unwrap();
    fs::write(
        root.join("config.json"),
        r#"{"api":"https://example.invalid"}"#,
    )
    .unwrap();

    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "core.autocrlf", "false"]);
    git(root, &["add", "-A"]);
    git(
        root,
        &[
            "-c",
            "user.email=waldo@example.invalid",
            "-c",
            "user.name=waldo",
            "commit",
            "-q",
            "-m",
            "index",
        ],
    );

    let url = Url::from_directory_path(root).unwrap();
    (dir, url)
}

fn opened(url: &Url) -> PackageIndex {
    PackageIndex::new_temp(url, None).unwrap()
}

#[test]
fn a_bare_add_reads_the_highest_version_out_of_the_index() {
    let (_dir, url) = index();
    let index = opened(&url);

    let resolved = registry::resolve_in(&index, url.as_str(), &name("roblox/roact"), None).unwrap();

    assert_eq!(resolved.spec, "roblox/roact@1.5.0");
}

#[test]
fn a_realm_comes_back_off_the_index() {
    let (_dir, url) = index();
    let index = opened(&url);

    let resolved =
        registry::resolve_in(&index, url.as_str(), &name("roblox/datastore"), None).unwrap();

    assert_eq!(resolved.realm, libwally::manifest::Realm::Server);
}

#[test]
fn an_explicit_version_is_honoured_against_the_index() {
    let (_dir, url) = index();
    let index = opened(&url);

    let resolved =
        registry::resolve_in(&index, url.as_str(), &name("roblox/roact"), Some("1.4.4")).unwrap();

    assert_eq!(resolved.spec, "roblox/roact@1.4.4");
}

#[test]
fn a_typo_is_turned_into_a_suggestion() {
    let (_dir, url) = index();
    let index = opened(&url);

    let error = registry::resolve_in(&index, url.as_str(), &name("roblox/ract"), None)
        .unwrap_err()
        .to_string();

    assert!(error.contains("Did you mean `roblox/roact`?"), "{error}");
}

#[test]
fn a_scope_nobody_has_published_reports_plainly() {
    let (_dir, url) = index();
    let index = opened(&url);

    let error = registry::resolve_in(&index, url.as_str(), &name("nobody/here"), None)
        .unwrap_err()
        .to_string();

    assert!(error.contains("could not find `nobody/here`"), "{error}");
    assert!(!error.contains("Did you mean"), "{error}");
}
