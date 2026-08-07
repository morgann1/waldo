use std::str::FromStr;

use libwally::manifest::Realm;
use libwally::package_name::PackageName;
use toml_edit::DocumentMut;
use waldo::edit::{self, Added, Naming, Removed};

const FIXTURE: &str = r#"# Example game. Keep [dependencies] sorted, everything else is append-only.

[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://github.com/UpliftGames/wally-index"
realm = "shared"

[dev-dependencies]
TestEZ   = "roblox/testez@0.4.1"    # pinned for the CI runner
Jest     = "jsdotlua/jest@3.6.1"

[dependencies]
Promise = "evaera/promise@4.0.0"
Roact = "roblox/roact@1.4.4"
"#;

fn fixture() -> DocumentMut {
    FIXTURE.parse().unwrap()
}

fn name(raw: &str) -> PackageName {
    PackageName::from_str(raw).unwrap()
}

#[test]
fn parsing_and_reserializing_changes_nothing() {
    assert_eq!(fixture().to_string(), FIXTURE);
}

#[test]
fn a_sorted_section_stays_sorted() {
    let mut doc = fixture();

    let outcome = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Derived("React"),
        "jsdotlua/react@17.0.1",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Inserted {
            alias: "React".to_string()
        }
    );
    assert_eq!(
        doc.to_string(),
        r#"# Example game. Keep [dependencies] sorted, everything else is append-only.

[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://github.com/UpliftGames/wally-index"
realm = "shared"

[dev-dependencies]
TestEZ   = "roblox/testez@0.4.1"    # pinned for the CI runner
Jest     = "jsdotlua/jest@3.6.1"

[dependencies]
Promise = "evaera/promise@4.0.0"
React = "jsdotlua/react@17.0.1"
Roact = "roblox/roact@1.4.4"
"#
    );
}

#[test]
fn an_unsorted_section_gets_an_append() {
    let mut doc = fixture();

    edit::add(
        &mut doc,
        Realm::Dev,
        Naming::Derived("Roblox"),
        "roblox/roblox@1.0.0",
    )
    .unwrap();

    assert_eq!(
        doc.to_string(),
        r#"# Example game. Keep [dependencies] sorted, everything else is append-only.

[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://github.com/UpliftGames/wally-index"
realm = "shared"

[dev-dependencies]
TestEZ   = "roblox/testez@0.4.1"    # pinned for the CI runner
Jest     = "jsdotlua/jest@3.6.1"
Roblox = "roblox/roblox@1.0.0"

[dependencies]
Promise = "evaera/promise@4.0.0"
Roact = "roblox/roact@1.4.4"
"#
    );
}

#[test]
fn a_missing_section_is_created() {
    let mut doc = fixture();

    edit::add(
        &mut doc,
        Realm::Server,
        Naming::Derived("Datastore"),
        "roblox/datastore@1.2.0",
    )
    .unwrap();

    assert_eq!(
        doc.to_string(),
        r#"# Example game. Keep [dependencies] sorted, everything else is append-only.

[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://github.com/UpliftGames/wally-index"
realm = "shared"

[dev-dependencies]
TestEZ   = "roblox/testez@0.4.1"    # pinned for the CI runner
Jest     = "jsdotlua/jest@3.6.1"

[dependencies]
Promise = "evaera/promise@4.0.0"
Roact = "roblox/roact@1.4.4"

[server-dependencies]
Datastore = "roblox/datastore@1.2.0"
"#
    );
}

#[test]
fn an_update_keeps_alignment_and_the_trailing_comment() {
    let mut doc = fixture();

    let outcome = edit::add(
        &mut doc,
        Realm::Dev,
        Naming::Derived("TestEZ"),
        "roblox/testez@0.4.2",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Updated {
            alias: "TestEZ".to_string(),
            from: "roblox/testez@0.4.1".to_string(),
        }
    );
    assert!(
        doc.to_string()
            .contains(r#"TestEZ   = "roblox/testez@0.4.2"    # pinned for the CI runner"#)
    );
}

#[test]
fn adding_what_is_already_there_touches_nothing() {
    let mut doc = fixture();

    let outcome = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Derived("Roact"),
        "roblox/roact@1.4.4",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Unchanged {
            alias: "Roact".to_string()
        }
    );
    assert_eq!(doc.to_string(), FIXTURE);
}

#[test]
fn the_alias_is_reused_even_when_the_caller_picks_another() {
    let mut doc = fixture();

    let outcome = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Derived("RoactRenderer"),
        "roblox/roact@1.5.0",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Updated {
            alias: "Roact".to_string(),
            from: "roblox/roact@1.4.4".to_string(),
        }
    );
    assert!(doc.to_string().contains(r#"Roact = "roblox/roact@1.5.0""#));
    assert!(!doc.to_string().contains("RoactRenderer"));
}

#[test]
fn an_alias_collision_is_an_error() {
    let mut doc = fixture();

    let error = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Derived("Roact"),
        "someone/roact@1.0.0",
    )
    .unwrap_err()
    .to_string();

    assert!(error.contains("`Roact`"), "{error}");
    assert!(error.contains("roblox/roact@1.4.4"), "{error}");
    assert_eq!(doc.to_string(), FIXTURE);
}

#[test]
fn remove_takes_the_line_out() {
    let mut doc = fixture();

    let outcome = edit::remove(&mut doc, Realm::Shared, &name("roblox/roact")).unwrap();

    assert_eq!(
        outcome,
        Removed::Removed {
            alias: "Roact".to_string(),
            emptied: false,
        }
    );
    assert_eq!(
        doc.to_string(),
        r#"# Example game. Keep [dependencies] sorted, everything else is append-only.

[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://github.com/UpliftGames/wally-index"
realm = "shared"

[dev-dependencies]
TestEZ   = "roblox/testez@0.4.1"    # pinned for the CI runner
Jest     = "jsdotlua/jest@3.6.1"

[dependencies]
Promise = "evaera/promise@4.0.0"
"#
    );
}

#[test]
fn remove_drops_a_section_it_empties() {
    let mut doc: DocumentMut = r#"[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://github.com/UpliftGames/wally-index"
realm = "shared"

[server-dependencies]
Datastore = "roblox/datastore@1.2.0"
"#
    .parse()
    .unwrap();

    let outcome = edit::remove(&mut doc, Realm::Server, &name("roblox/datastore")).unwrap();

    assert_eq!(
        outcome,
        Removed::Removed {
            alias: "Datastore".to_string(),
            emptied: true,
        }
    );
    assert_eq!(
        doc.to_string(),
        r#"[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://github.com/UpliftGames/wally-index"
realm = "shared"
"#
    );
}

#[test]
fn removing_what_is_not_there_reports_missing() {
    let mut doc = fixture();

    let outcome = edit::remove(&mut doc, Realm::Server, &name("roblox/roact")).unwrap();

    assert_eq!(outcome, Removed::Missing);
    assert_eq!(doc.to_string(), FIXTURE);
}

#[test]
fn an_explicit_alias_is_used_verbatim() {
    let mut doc = fixture();

    let outcome = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Explicit("profile_store"),
        "lm-loleris/profilestore@1.0.3",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Inserted {
            alias: "profile_store".to_string()
        }
    );
    assert!(
        doc.to_string()
            .contains(r#"profile_store = "lm-loleris/profilestore@1.0.3""#)
    );
}

#[test]
fn an_explicit_alias_refuses_to_rename_an_existing_entry() {
    let mut doc = fixture();

    let error = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Explicit("RoactCompat"),
        "roblox/roact@1.5.0",
    )
    .unwrap_err()
    .to_string();

    assert!(
        error.contains("already in `[dependencies]` as `Roact`"),
        "{error}"
    );
    assert!(error.contains("RoactCompat"), "{error}");
    assert_eq!(doc.to_string(), FIXTURE);
}

#[test]
fn an_explicit_alias_matching_the_existing_one_still_updates() {
    let mut doc = fixture();

    let outcome = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Explicit("Roact"),
        "roblox/roact@1.5.0",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Updated {
            alias: "Roact".to_string(),
            from: "roblox/roact@1.4.4".to_string(),
        }
    );
}

#[test]
fn an_explicit_alias_still_collides_with_another_package() {
    let mut doc = fixture();

    let error = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Explicit("Promise"),
        "someone/else@1.0.0",
    )
    .unwrap_err()
    .to_string();

    assert!(error.contains("`Promise`"), "{error}");
    assert_eq!(doc.to_string(), FIXTURE);
}
