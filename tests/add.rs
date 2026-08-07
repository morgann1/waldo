use libwally::manifest::Realm;
use waldo::edit::{self, Added, Naming};

mod common;
use common::{FIXTURE, fixture};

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
