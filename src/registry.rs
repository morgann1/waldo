use std::fs;
use std::path::Path;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use libwally::manifest::{Manifest, Realm};
use libwally::package_index::PackageIndex;
use libwally::package_name::PackageName;
use libwally::package_req::PackageReq;
use semver::Version;
use url::Url;

use crate::edit::section_key;

#[derive(Debug)]
pub struct Resolved {
    pub spec: String,
    pub version: Version,
    pub realm: Realm,
}

pub fn resolve(registry: &str, name: &PackageName, wanted: Option<&str>) -> Result<Resolved> {
    let index = open(registry)?;
    resolve_in(&index, registry, name, wanted)
}

pub fn open(registry: &str) -> Result<PackageIndex> {
    let url = Url::parse(registry)
        .with_context(|| format!("`{registry}` is not a valid registry URL"))?;

    // `PackageIndex::new` fetches on the way out, so updating again here would
    // be a second trip for the same result.
    PackageIndex::new(&url, None)
        .with_context(|| format!("could not open the package index at {registry}"))
}

pub fn resolve_in(
    index: &PackageIndex,
    registry: &str,
    name: &PackageName,
    wanted: Option<&str>,
) -> Result<Resolved> {
    let metadata = match index.get_package_metadata(name) {
        Ok(metadata) => metadata,
        Err(_) => match nearest(index.path(), name) {
            Some(nearest) => bail!(
                "could not find `{name}` in the index. Did you mean `{}/{nearest}`?",
                name.scope()
            ),
            None => bail!("could not find `{name}` in the index at {registry}"),
        },
    };

    select(&metadata.versions, name, wanted)
}

/// Picks a version out of what the index published. Kept free of I/O so the
/// choosing can be tested without a registry to talk to.
pub fn select(
    published: &[Manifest],
    name: &PackageName,
    wanted: Option<&str>,
) -> Result<Resolved> {
    let entry = match wanted {
        Some(wanted) => {
            let req = PackageReq::from_str(&format!("{name}@{wanted}"))
                .with_context(|| format!("`{wanted}` is not a valid version requirement"))?;

            highest(
                published
                    .iter()
                    .filter(|entry| req.version_req().matches(&entry.package.version)),
            )
            .with_context(|| format!("`{name}` has no version matching `{wanted}`"))?
        }
        None => highest(
            published
                .iter()
                .filter(|entry| entry.package.version.pre.is_empty()),
        )
        .or_else(|| highest(published.iter()))
        .with_context(|| format!("`{name}` has no published versions"))?,
    };

    let spec = match wanted {
        Some(wanted) => format!("{name}@{wanted}"),
        None => format!("{name}@{}", entry.package.version),
    };

    Ok(Resolved {
        spec,
        version: entry.package.version.clone(),
        realm: entry.package.realm,
    })
}

fn highest<'a>(entries: impl Iterator<Item = &'a Manifest>) -> Option<&'a Manifest> {
    entries.max_by(|left, right| left.package.version.cmp(&right.package.version))
}

pub fn check_realm(target: Realm, declared: Realm, name: &PackageName) -> Result<()> {
    if Realm::is_dependency_valid(target, declared) {
        return Ok(());
    }

    bail!(
        "`{name}` is a {} package, so it cannot go in `[{}]`. \
         Shared code replicates to clients, and {} code must not. Try `{}`.",
        label(declared),
        section_key(target),
        label(declared),
        flag(declared),
    )
}

fn flag(realm: Realm) -> &'static str {
    match realm {
        Realm::Server => "-S",
        Realm::Dev => "-D",
        Realm::Shared => "no flag",
    }
}

/// Looks for a published name close enough to be a typo of the one asked for.
/// The index is a git checkout on disk, so the scope is just a directory.
pub fn nearest(index_root: &Path, name: &PackageName) -> Option<String> {
    let entries = fs::read_dir(index_root.join(name.scope())).ok()?;

    entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .map(|candidate| (distance(name.name(), &candidate), candidate))
        .filter(|(distance, _)| *distance <= 2)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate)
}

fn distance(from: &str, to: &str) -> usize {
    let to: Vec<char> = to.chars().collect();

    let mut previous: Vec<usize> = (0..=to.len()).collect();
    let mut current = vec![0; to.len() + 1];

    for (row, from_char) in from.chars().enumerate() {
        current[0] = row + 1;

        for (column, to_char) in to.iter().enumerate() {
            let substitution = previous[column] + usize::from(from_char != *to_char);
            current[column + 1] = substitution
                .min(previous[column + 1] + 1)
                .min(current[column] + 1);
        }

        std::mem::swap(&mut previous, &mut current);
    }

    previous[to.len()]
}

pub fn label(realm: Realm) -> &'static str {
    match realm {
        Realm::Server => "server",
        Realm::Shared => "shared",
        Realm::Dev => "dev",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(target: Realm, declared: Realm) -> Result<()> {
        check_realm(
            target,
            declared,
            &PackageName::from_str("lm-loleris/profilestore").unwrap(),
        )
    }

    fn published(entries: &[(&str, &str)]) -> Vec<Manifest> {
        entries
            .iter()
            .map(|(version, realm)| {
                let source = format!(
                    r#"
[package]
name = "roblox/roact"
version = "{version}"
registry = "https://example.invalid"
realm = "{realm}"
"#
                );

                Manifest::from_slice(source.as_bytes()).unwrap()
            })
            .collect()
    }

    fn roact() -> PackageName {
        PackageName::from_str("roblox/roact").unwrap()
    }

    #[test]
    fn a_bare_add_takes_the_highest_version() {
        let published = published(&[
            ("1.4.4", "shared"),
            ("1.5.0", "shared"),
            ("1.0.0", "shared"),
        ]);
        let resolved = select(&published, &roact(), None).unwrap();

        assert_eq!(resolved.spec, "roblox/roact@1.5.0");
        assert_eq!(resolved.realm, Realm::Shared);
    }

    #[test]
    fn order_in_the_index_does_not_matter() {
        let ascending = published(&[("1.0.0", "shared"), ("1.5.0", "shared")]);
        let descending = published(&[("1.5.0", "shared"), ("1.0.0", "shared")]);

        assert_eq!(
            select(&ascending, &roact(), None).unwrap().spec,
            select(&descending, &roact(), None).unwrap().spec
        );
    }

    #[test]
    fn a_prerelease_is_not_the_latest() {
        let published = published(&[("1.4.4", "shared"), ("2.0.0-rc.1", "shared")]);

        assert_eq!(
            select(&published, &roact(), None).unwrap().spec,
            "roblox/roact@1.4.4"
        );
    }

    #[test]
    fn a_prerelease_is_used_when_it_is_all_there_is() {
        let published = published(&[("2.0.0-rc.1", "shared")]);

        assert_eq!(
            select(&published, &roact(), None).unwrap().spec,
            "roblox/roact@2.0.0-rc.1"
        );
    }

    #[test]
    fn an_explicit_version_is_written_as_the_user_typed_it() {
        let published = published(&[("1.4.4", "shared"), ("1.5.0", "shared")]);

        assert_eq!(
            select(&published, &roact(), Some("1.4.4")).unwrap().spec,
            "roblox/roact@1.4.4"
        );
    }

    #[test]
    fn an_explicit_version_resolves_to_the_highest_in_its_range() {
        let published = published(&[("1.4.4", "server"), ("1.5.0", "shared")]);
        let resolved = select(&published, &roact(), Some("1.4.4")).unwrap();

        assert_eq!(resolved.spec, "roblox/roact@1.4.4");
        assert_eq!(resolved.realm, Realm::Shared);
    }

    #[test]
    fn a_version_outside_the_range_does_not_supply_the_realm() {
        let published = published(&[("1.4.4", "server"), ("2.0.0", "shared")]);
        let resolved = select(&published, &roact(), Some("1.4.4")).unwrap();

        assert_eq!(resolved.realm, Realm::Server);
    }

    #[test]
    fn a_version_nobody_published_is_an_error() {
        let published = published(&[("1.4.4", "shared")]);
        let error = select(&published, &roact(), Some("99.0.0"))
            .unwrap_err()
            .to_string();

        assert!(error.contains("no version matching `99.0.0`"), "{error}");
    }

    #[test]
    fn a_package_with_no_versions_is_an_error() {
        assert!(select(&[], &roact(), None).is_err());
    }

    #[test]
    fn a_near_miss_is_suggested() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("roblox")).unwrap();
        fs::write(root.path().join("roblox/roact"), "").unwrap();

        let typo = PackageName::from_str("roblox/ract").unwrap();

        assert_eq!(nearest(root.path(), &typo), Some("roact".to_string()));
    }

    #[test]
    fn something_unrelated_is_not_suggested() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("roblox")).unwrap();
        fs::write(root.path().join("roblox/roact"), "").unwrap();

        let unrelated = PackageName::from_str("roblox/datastore").unwrap();

        assert_eq!(nearest(root.path(), &unrelated), None);
    }

    #[test]
    fn a_missing_scope_suggests_nothing() {
        let root = tempfile::tempdir().unwrap();
        let name = PackageName::from_str("nobody/here").unwrap();

        assert_eq!(nearest(root.path(), &name), None);
    }

    #[test]
    fn shared_takes_only_shared() {
        assert!(check(Realm::Shared, Realm::Shared).is_ok());
        assert!(check(Realm::Shared, Realm::Server).is_err());
        assert!(check(Realm::Shared, Realm::Dev).is_err());
    }

    #[test]
    fn server_takes_anything() {
        assert!(check(Realm::Server, Realm::Shared).is_ok());
        assert!(check(Realm::Server, Realm::Server).is_ok());
        assert!(check(Realm::Server, Realm::Dev).is_ok());
    }

    #[test]
    fn dev_takes_anything() {
        assert!(check(Realm::Dev, Realm::Shared).is_ok());
        assert!(check(Realm::Dev, Realm::Server).is_ok());
        assert!(check(Realm::Dev, Realm::Dev).is_ok());
    }

    #[test]
    fn a_refusal_names_the_realm_and_the_flag_that_would_work() {
        let error = check(Realm::Shared, Realm::Server).unwrap_err().to_string();

        assert!(error.contains("is a server package"), "{error}");
        assert!(error.contains("[dependencies]"), "{error}");
        assert!(error.contains("`-S`"), "{error}");
    }

    #[test]
    fn a_dev_package_is_not_told_to_try_dash_s() {
        let error = check(Realm::Shared, Realm::Dev).unwrap_err().to_string();

        assert!(error.contains("`-D`"), "{error}");
        assert!(!error.contains("`-S`"), "{error}");
    }
}
