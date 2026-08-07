use libwally::manifest::Realm;
use toml_edit::DocumentMut;
use waldo::edit::{self, Removed};

mod common;
use common::{FIXTURE, fixture, name};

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
