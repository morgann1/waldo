use std::str::FromStr;

use anyhow::{Result, bail};
use libwally::manifest::{Manifest, Realm};
use libwally::package_name::PackageName;
use toml_edit::DocumentMut;
use waldo::outdated::{self, Checked, Status};
use waldo::registry::{self, Resolved};
use waldo::upgrade::{Upgraded, upgrade};

/// Stands in for the index. Picks versions with the real `registry::select`,
/// so ranges mean here what they mean in the CLI.
fn index(
    published: &[(&str, &str, &str)],
) -> impl Fn(&PackageName, Option<&str>) -> Result<Resolved> {
    let published: Vec<Manifest> = published
        .iter()
        .map(|(name, version, realm)| {
            let source = format!(
                r#"
[package]
name = "{name}"
version = "{version}"
registry = "https://example.invalid"
realm = "{realm}"
"#
            );

            Manifest::from_slice(source.as_bytes()).unwrap()
        })
        .collect();

    move |name, wanted| {
        let versions: Vec<Manifest> = published
            .iter()
            .filter(|entry| entry.package.name == *name)
            .cloned()
            .collect();

        if versions.is_empty() {
            bail!("could not find `{name}` in the index");
        }

        registry::select(&versions, name, wanted)
    }
}

fn check(source: &str, published: &[(&str, &str, &str)]) -> Vec<Checked> {
    let doc: DocumentMut = source.parse().unwrap();
    outdated::check(&doc, index(published)).unwrap()
}

fn statuses(checked: &[Checked]) -> Vec<(&str, Status)> {
    checked
        .iter()
        .map(|entry| (entry.alias.as_str(), entry.status))
        .collect()
}

const MANIFEST: &str = r#"[dependencies]
Promise = "evaera/promise@4.0.0"
Roact = "roblox/roact@1.4.4"
Knit = "sleitnick/knit@>=1.0.0, <1.5.0"

[server-dependencies]
ProfileStore = "lm-loleris/profilestore@1.0.0"

[dev-dependencies]
TestEZ = "roblox/testez@0.4.1"
"#;

const PUBLISHED: &[(&str, &str, &str)] = &[
    ("evaera/promise", "4.0.0", "shared"),
    ("roblox/roact", "1.4.4", "shared"),
    ("roblox/roact", "17.0.0", "shared"),
    ("sleitnick/knit", "1.4.0", "shared"),
    ("sleitnick/knit", "1.7.0", "shared"),
    ("lm-loleris/profilestore", "1.0.3", "server"),
    ("roblox/testez", "0.4.2", "shared"),
];

#[test]
fn every_section_reports_what_is_behind_and_leaves_out_what_is_not() {
    assert_eq!(
        outdated::render(&check(MANIFEST, PUBLISHED)),
        "\
[dependencies]
  Roact  roblox/roact@1.4.4              -> 17.0.0
  Knit   sleitnick/knit@>=1.0.0, <1.5.0  -> 1.7.0  (held by a range or a pin)

[server-dependencies]
  ProfileStore  lm-loleris/profilestore@1.0.0  -> 1.0.3

[dev-dependencies]
  TestEZ  roblox/testez@0.4.1  -> 0.4.2

run `waldo upgrade` to move 3 of them
"
    );
}

#[test]
fn upgrade_moves_exactly_what_outdated_said_it_would() {
    let promised: Vec<String> = check(MANIFEST, PUBLISHED)
        .into_iter()
        .filter(|entry| entry.status == Status::Upgradable)
        .map(|entry| entry.alias)
        .collect();

    let mut doc: DocumentMut = MANIFEST.parse().unwrap();
    let resolve = index(PUBLISHED);
    let moved: Vec<String> = upgrade(&mut doc, |name| resolve(name, None))
        .unwrap()
        .into_iter()
        .filter_map(|outcome| match outcome {
            Upgraded::Moved { alias, .. } => Some(alias),
            _ => None,
        })
        .collect();

    assert_eq!(promised, moved);
}

#[test]
fn a_range_or_a_pin_is_outdated_only_when_it_shuts_the_newest_release_out() {
    let checked = check(
        r#"[dependencies]
Pinned = "roblox/roact@=1.4.4"
Major = "roblox/roact@1"
Open = "roblox/roact@>=1.0.0"
"#,
        &[
            ("roblox/roact", "1.4.4", "shared"),
            ("roblox/roact", "1.5.0", "shared"),
        ],
    );

    assert_eq!(
        statuses(&checked),
        [
            ("Pinned", Status::Held),
            ("Major", Status::Current),
            ("Open", Status::Current),
        ]
    );
}

#[test]
fn nothing_past_the_newest_release_counts_as_outdated() {
    let checked = check(
        r#"[dependencies]
Plain = "jsdotlua/react@18.0.0-rc.1"
Pinned = "jsdotlua/react@=18.0.0-rc.1"
"#,
        &[
            ("jsdotlua/react", "17.2.1", "shared"),
            ("jsdotlua/react", "18.0.0-rc.1", "shared"),
        ],
    );

    assert_eq!(
        statuses(&checked),
        [("Plain", Status::Current), ("Pinned", Status::Current)]
    );
}

#[test]
fn a_release_that_moved_to_the_server_realm_is_shown_and_upgrade_is_not_suggested() {
    let checked = check(
        r#"[dependencies]
Promise = "evaera/promise@4.0.0"
Roact = "roblox/roact@1.4.4"
"#,
        &[
            ("evaera/promise", "5.0.0", "server"),
            ("roblox/roact", "1.5.0", "shared"),
        ],
    );

    assert_eq!(checked[0].status, Status::Blocked(Realm::Server));
    assert_eq!(
        outdated::render(&checked),
        "\
[dependencies]
  Promise  evaera/promise@4.0.0  -> 5.0.0  (now a server package)
  Roact    roblox/roact@1.4.4    -> 1.5.0

`waldo upgrade` will refuse to run until you pin or move Promise
"
    );
}

#[test]
fn upgrade_is_not_suggested_when_everything_behind_is_held() {
    let checked = check(
        "[dependencies]\nRoact = \"roblox/roact@=1.4.4\"\n",
        &[
            ("roblox/roact", "1.4.4", "shared"),
            ("roblox/roact", "1.5.0", "shared"),
        ],
    );

    assert_eq!(
        outdated::render(&checked),
        "\
[dependencies]
  Roact  roblox/roact@=1.4.4  -> 1.5.0  (held by a range or a pin)
"
    );
}

#[test]
fn up_to_date_and_empty_manifests_say_which_they_are() {
    let current = check(
        "[dependencies]\nPromise = \"evaera/promise@4.0.0\"\n",
        PUBLISHED,
    );
    let empty = check("[package]\nname = \"morgann1/empty\"\n", PUBLISHED);

    assert_eq!(
        outdated::render(&current),
        "everything in wally.toml is up to date\n"
    );
    assert!(outdated::render(&empty).contains("no dependencies in wally.toml yet"));
}

#[test]
fn a_package_the_index_has_lost_is_an_error() {
    let doc: DocumentMut = MANIFEST.parse().unwrap();
    let name = PackageName::from_str("evaera/promise").unwrap();

    let error = outdated::check(&doc, index(&[])).unwrap_err().to_string();

    assert!(
        error.contains(&format!("could not find `{name}`")),
        "{error}"
    );
}
