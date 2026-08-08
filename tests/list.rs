use toml_edit::DocumentMut;
use waldo::list::{self, EMPTY};

mod common;

fn render(source: &str) -> String {
    let doc: DocumentMut = source.parse().unwrap();
    list::render(&doc)
}

#[test]
fn every_section_is_shown_with_its_aliases_lined_up() {
    assert_eq!(
        list::render(&common::fixture()),
        "\
[dependencies]
  Promise  evaera/promise@4.0.0
  Roact    roblox/roact@1.4.4

[dev-dependencies]
  TestEZ  roblox/testez@0.4.1
  Jest    jsdotlua/jest@3.6.1
"
    );
}

#[test]
fn sections_come_out_in_realm_order_whatever_the_file_says() {
    let out = render(
        r#"[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://example.invalid"
realm = "shared"

[dev-dependencies]
TestEZ = "roblox/testez@0.4.1"

[server-dependencies]
ProfileStore = "lm-loleris/profilestore@1.0.3"

[dependencies]
Roact = "roblox/roact@1.4.4"
"#,
    );

    assert_eq!(
        out,
        "\
[dependencies]
  Roact  roblox/roact@1.4.4

[server-dependencies]
  ProfileStore  lm-loleris/profilestore@1.0.3

[dev-dependencies]
  TestEZ  roblox/testez@0.4.1
"
    );
}

#[test]
fn entries_keep_the_order_the_file_put_them_in() {
    let out = render(
        r#"[dependencies]
Roact = "roblox/roact@1.4.4"
Promise = "evaera/promise@4.0.0"
"#,
    );

    assert_eq!(
        out,
        "\
[dependencies]
  Roact    roblox/roact@1.4.4
  Promise  evaera/promise@4.0.0
"
    );
}

/// `PackageReq` renders a `VersionReq`, which turns `4.0.0` into `^4.0.0`.
/// `list` reads the raw string so what it prints is what the file says.
#[test]
fn a_version_is_shown_exactly_as_it_was_written() {
    let out = render(
        r#"[dependencies]
Bare = "evaera/promise@4.0.0"
Caret = "roblox/roact@^1.4.4"
Range = "sleitnick/knit@>=1.0.0, <2.0.0"
Loose = "roblox/testez@0.4"
"#,
    );

    assert!(out.contains("evaera/promise@4.0.0"), "{out}");
    assert!(out.contains("roblox/roact@^1.4.4"), "{out}");
    assert!(out.contains("sleitnick/knit@>=1.0.0, <2.0.0"), "{out}");
    assert!(out.contains("roblox/testez@0.4"), "{out}");
    assert!(!out.contains("promise@^4.0.0"), "{out}");
}

#[test]
fn hand_picked_aliases_are_shown_as_they_are() {
    assert_eq!(
        list::render(&common::hand_named()),
        "\
[dependencies]
  my_promise  evaera/promise@4.0.0
  signal      sleitnick/signal@2.0.3
"
    );
}

#[test]
fn a_manifest_with_no_dependencies_says_so() {
    let out = render(
        r#"[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://example.invalid"
realm = "shared"
"#,
    );

    assert_eq!(out, format!("{EMPTY}\n"));
}

#[test]
fn a_section_that_is_present_but_empty_is_not_printed() {
    let out = render(
        r#"[dependencies]

[dev-dependencies]
TestEZ = "roblox/testez@0.4.1"
"#,
    );

    assert!(!out.contains("[dependencies]"), "{out}");
    assert!(out.contains("[dev-dependencies]"), "{out}");
}

#[test]
fn every_section_empty_is_the_same_as_having_none() {
    let out = render(
        r#"[dependencies]

[server-dependencies]

[dev-dependencies]
"#,
    );

    assert_eq!(out, format!("{EMPTY}\n"));
}

#[test]
fn comments_and_alignment_in_the_file_do_not_reach_the_output() {
    let out = render(
        r#"[dependencies]
Promise   =    "evaera/promise@4.0.0"   # the good one
Roact = "roblox/roact@1.4.4"
"#,
    );

    assert_eq!(
        out,
        "\
[dependencies]
  Promise  evaera/promise@4.0.0
  Roact    roblox/roact@1.4.4
"
    );
}

#[test]
fn a_dependency_wally_could_not_read_is_shown_rather_than_hidden() {
    let out = render(
        r#"[dependencies]
Roact = "roblox/roact@1.4.4"
Odd = { version = "1.0.0" }
"#,
    );

    assert!(out.contains("Roact  roblox/roact@1.4.4"), "{out}");
    assert!(out.contains("Odd"), "{out}");
}
