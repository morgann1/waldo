use anyhow::{Result, bail};
use libwally::manifest::Realm;
use libwally::package_name::PackageName;
use semver::Version;
use toml_edit::DocumentMut;
use waldo::registry::Resolved;
use waldo::upgrade::{Upgraded, upgrade};

const MANIFEST: &str = r#"# Keep [dependencies] sorted.

[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://github.com/UpliftGames/wally-index"
realm = "shared"

[dependencies]
Promise = "evaera/promise@4.0.0"
Roact   = "roblox/roact@1.4.4"    # the last one before hooks

[server-dependencies]
ProfileStore = "lm-loleris/profilestore@1.0.0"

[dev-dependencies]
TestEZ = "roblox/testez@0.4.1"
"#;

/// Stands in for the index. Every package it knows is at the version listed.
fn index(published: &[(&str, &str, Realm)]) -> impl FnMut(&PackageName) -> Result<Resolved> {
    let published: Vec<(String, Version, Realm)> = published
        .iter()
        .map(|(name, version, realm)| (name.to_string(), Version::parse(version).unwrap(), *realm))
        .collect();

    move |name| {
        let Some((_, version, realm)) = published
            .iter()
            .find(|(published, _, _)| *published == name.to_string())
        else {
            bail!("could not find `{name}` in the index");
        };

        Ok(Resolved {
            spec: format!("{name}@{version}"),
            version: version.clone(),
            realm: *realm,
        })
    }
}

fn doc(source: &str) -> DocumentMut {
    source.parse().unwrap()
}

fn moved(alias: &str, from: &str, to: &str) -> Upgraded {
    Upgraded::Moved {
        alias: alias.to_string(),
        from: from.to_string(),
        to: to.to_string(),
    }
}

fn current(alias: &str) -> Upgraded {
    Upgraded::Current {
        alias: alias.to_string(),
    }
}

#[test]
fn every_section_moves_and_the_formatting_stays() {
    let mut doc = doc(MANIFEST);

    let outcomes = upgrade(
        &mut doc,
        index(&[
            ("evaera/promise", "4.0.0", Realm::Shared),
            ("roblox/roact", "1.5.0", Realm::Shared),
            ("lm-loleris/profilestore", "1.0.3", Realm::Server),
            ("roblox/testez", "0.4.2", Realm::Shared),
        ]),
    )
    .unwrap();

    assert_eq!(
        outcomes,
        [
            current("Promise"),
            moved("Roact", "roblox/roact@1.4.4", "roblox/roact@1.5.0"),
            moved(
                "ProfileStore",
                "lm-loleris/profilestore@1.0.0",
                "lm-loleris/profilestore@1.0.3"
            ),
            moved("TestEZ", "roblox/testez@0.4.1", "roblox/testez@0.4.2"),
        ]
    );
    assert_eq!(
        doc.to_string(),
        r#"# Keep [dependencies] sorted.

[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://github.com/UpliftGames/wally-index"
realm = "shared"

[dependencies]
Promise = "evaera/promise@4.0.0"
Roact   = "roblox/roact@1.5.0"    # the last one before hooks

[server-dependencies]
ProfileStore = "lm-loleris/profilestore@1.0.3"

[dev-dependencies]
TestEZ = "roblox/testez@0.4.2"
"#
    );
}

#[test]
fn a_new_major_is_taken() {
    let mut doc = doc(MANIFEST);

    upgrade(
        &mut doc,
        index(&[
            ("evaera/promise", "4.0.0", Realm::Shared),
            ("roblox/roact", "17.0.0", Realm::Shared),
            ("lm-loleris/profilestore", "1.0.0", Realm::Server),
            ("roblox/testez", "0.4.1", Realm::Shared),
        ]),
    )
    .unwrap();

    assert!(
        doc.to_string()
            .contains(r#"Roact   = "roblox/roact@17.0.0"    # the last one before hooks"#),
        "{doc}"
    );
}

#[test]
fn an_up_to_date_manifest_comes_back_byte_for_byte() {
    let mut doc = doc(MANIFEST);

    upgrade(
        &mut doc,
        index(&[
            ("evaera/promise", "4.0.0", Realm::Shared),
            ("roblox/roact", "1.4.4", Realm::Shared),
            ("lm-loleris/profilestore", "1.0.0", Realm::Server),
            ("roblox/testez", "0.4.1", Realm::Shared),
        ]),
    )
    .unwrap();

    assert_eq!(doc.to_string(), MANIFEST);
}

#[test]
fn ranges_and_pins_are_left_alone_without_asking_the_index() {
    let source = r#"[dependencies]
Pinned = "roblox/roact@=1.4.4"
Ranged = "evaera/promise@>=4.0.0, <5.0.0"
Major = "sleitnick/signal@1"
"#;
    let mut doc = doc(source);

    let outcomes = upgrade(&mut doc, index(&[])).unwrap();

    assert_eq!(
        outcomes,
        [
            Upgraded::Held {
                alias: "Pinned".to_string(),
                spec: "roblox/roact@=1.4.4".to_string(),
            },
            Upgraded::Held {
                alias: "Ranged".to_string(),
                spec: "evaera/promise@>=4.0.0, <5.0.0".to_string(),
            },
            Upgraded::Held {
                alias: "Major".to_string(),
                spec: "sleitnick/signal@1".to_string(),
            },
        ]
    );
    assert_eq!(doc.to_string(), source);
}

#[test]
fn a_prerelease_past_the_latest_release_is_not_downgraded() {
    let source = "[dependencies]\nReact = \"jsdotlua/react@18.0.0-rc.1\"\n";
    let mut doc = doc(source);

    let outcomes = upgrade(
        &mut doc,
        index(&[("jsdotlua/react", "17.2.1", Realm::Shared)]),
    )
    .unwrap();

    assert_eq!(
        outcomes,
        [Upgraded::Ahead {
            alias: "React".to_string(),
            spec: "jsdotlua/react@18.0.0-rc.1".to_string(),
            latest: Version::parse("17.2.1").unwrap(),
        }]
    );
    assert_eq!(doc.to_string(), source);
}

#[test]
fn a_release_that_moved_to_the_server_realm_is_refused() {
    let mut doc = doc(MANIFEST);

    let error = upgrade(
        &mut doc,
        index(&[
            ("evaera/promise", "5.0.0", Realm::Server),
            ("roblox/roact", "1.4.4", Realm::Shared),
            ("lm-loleris/profilestore", "1.0.0", Realm::Server),
            ("roblox/testez", "0.4.1", Realm::Shared),
        ]),
    )
    .unwrap_err();
    let message = format!("{error:#}");

    assert!(
        message.contains("could not upgrade `evaera/promise` to 5.0.0"),
        "{message}"
    );
    assert!(message.contains("is a server package"), "{message}");
}

#[test]
fn a_package_the_index_has_lost_is_an_error() {
    let mut doc = doc(MANIFEST);

    let error = upgrade(&mut doc, index(&[])).unwrap_err().to_string();

    assert!(error.contains("could not find `evaera/promise`"), "{error}");
}

#[test]
fn a_manifest_with_no_dependencies_has_nothing_to_report() {
    let mut doc = doc("[package]\nname = \"morgann1/empty\"\n");

    assert_eq!(upgrade(&mut doc, index(&[])).unwrap(), []);
}
