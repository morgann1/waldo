use std::str::FromStr;

use anyhow::{Context, Result};
use libwally::package_name::PackageName;
use libwally::package_req::PackageReq;
use semver::Version;
use toml_edit::{DocumentMut, Item};

use crate::edit::{self, REALMS, section_key};
use crate::registry::{self, Resolved};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Upgraded {
    Moved {
        alias: String,
        from: String,
        to: String,
    },
    Current {
        alias: String,
    },
    /// A range or a pin says more than "this version or newer", and rewriting
    /// it as a plain version would throw that away.
    Held {
        alias: String,
        spec: String,
    },
    /// On a prerelease past the newest release. Moving would be a downgrade.
    Ahead {
        alias: String,
        spec: String,
        latest: Version,
    },
}

/// Moves every dependency written as a plain version to the newest release
/// `latest` reports for it, in all three sections. `latest` is the index in
/// the CLI and a fake in tests. On an error the document may be half edited,
/// so the caller must drop it rather than write it.
pub fn upgrade(
    doc: &mut DocumentMut,
    mut latest: impl FnMut(&PackageName) -> Result<Resolved>,
) -> Result<Vec<Upgraded>> {
    let mut outcomes = Vec::new();

    for realm in REALMS {
        let key = section_key(realm);

        for (alias, spec) in entries(doc, key) {
            let req = PackageReq::from_str(&spec).with_context(|| {
                format!("`{alias}` in `[{key}]` is `{spec}`, not a `scope/name@version`")
            })?;

            let Some(current) = plain_version(&spec) else {
                outcomes.push(Upgraded::Held { alias, spec });
                continue;
            };

            let resolved = latest(req.name())?;

            if resolved.version == current {
                outcomes.push(Upgraded::Current { alias });
                continue;
            }

            if resolved.version < current {
                outcomes.push(Upgraded::Ahead {
                    alias,
                    spec,
                    latest: resolved.version,
                });
                continue;
            }

            // A package can change realms between releases. The old line was
            // legal, but that says nothing about the new one.
            registry::check_realm(realm, resolved.realm, req.name()).with_context(|| {
                format!("could not upgrade `{}` to {}", req.name(), resolved.version)
            })?;

            if let Some(table) = doc.get_mut(key).and_then(Item::as_table_mut) {
                edit::respec(table, &alias, &resolved.spec);
            }

            outcomes.push(Upgraded::Moved {
                alias,
                from: spec,
                to: resolved.spec,
            });
        }
    }

    Ok(outcomes)
}

pub(crate) fn entries(doc: &DocumentMut, key: &str) -> Vec<(String, String)> {
    let Some(table) = doc.get(key).and_then(Item::as_table) else {
        return Vec::new();
    };

    table
        .iter()
        .filter_map(|(alias, item)| Some((alias.to_string(), item.as_str()?.to_string())))
        .collect()
}

/// `roblox/roact@1.4.4` is a plain version. `@1`, `@=1.4.4` and
/// `@>=1.0.0, <2.0.0` are requirements someone chose on purpose.
pub(crate) fn plain_version(spec: &str) -> Option<Version> {
    let (_, version) = spec.split_once('@')?;
    Version::parse(version).ok()
}
