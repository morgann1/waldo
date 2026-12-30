use std::str::FromStr;

use anyhow::{Context, Result};
use libwally::manifest::Realm;
use libwally::package_name::PackageName;
use libwally::package_req::PackageReq;
use semver::Version;
use toml_edit::DocumentMut;

use crate::edit::{REALMS, section_key};
use crate::list;
use crate::registry::{Resolved, label};
use crate::upgrade::{entries, plain_version};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub section: Realm,
    pub alias: String,
    pub spec: String,
    pub latest: Version,
    pub status: Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Current,
    /// `waldo upgrade` would move it.
    Upgradable,
    /// A range or a pin that shuts the newest release out. `waldo upgrade`
    /// leaves these alone.
    Held,
    /// The newest release declares this realm, which the section cannot take.
    /// `waldo upgrade` refuses the whole run over one of these.
    Blocked(Realm),
}

/// Compares every dependency in all three sections with its newest release.
/// `resolve` takes the version requirement to match, or `None` for the newest
/// release. It is the index in the CLI and a fake in tests.
pub fn check(
    doc: &DocumentMut,
    mut resolve: impl FnMut(&PackageName, Option<&str>) -> Result<Resolved>,
) -> Result<Vec<Checked>> {
    let mut checked = Vec::new();

    for section in REALMS {
        let key = section_key(section);

        for (alias, spec) in entries(doc, key) {
            let req = PackageReq::from_str(&spec).with_context(|| {
                format!("`{alias}` in `[{key}]` is `{spec}`, not a `scope/name@version`")
            })?;

            let latest = resolve(req.name(), None)?;

            let status = match plain_version(&spec) {
                Some(current) if latest.version <= current => Status::Current,
                Some(_) if Realm::is_dependency_valid(section, latest.realm) => Status::Upgradable,
                Some(_) => Status::Blocked(latest.realm),
                None => {
                    // A range that already reaches the newest release is not
                    // behind, so compare against the best version it allows.
                    let wanted = spec.split_once('@').map(|(_, wanted)| wanted);
                    let allowed = resolve(req.name(), wanted)?;

                    if latest.version <= allowed.version {
                        Status::Current
                    } else {
                        Status::Held
                    }
                }
            };

            checked.push(Checked {
                section,
                alias,
                spec,
                latest: latest.version,
                status,
            });
        }
    }

    Ok(checked)
}

pub fn render(checked: &[Checked]) -> String {
    if checked.is_empty() {
        return format!("{}\n", list::EMPTY);
    }

    let outdated: Vec<&Checked> = checked
        .iter()
        .filter(|entry| entry.status != Status::Current)
        .collect();

    if outdated.is_empty() {
        return "everything in wally.toml is up to date\n".to_string();
    }

    let mut blocks: Vec<String> = REALMS
        .into_iter()
        .filter_map(|section| render_section(section, &outdated))
        .collect();

    blocks.extend(next_step(&outdated));
    blocks.join("\n")
}

fn render_section(section: Realm, outdated: &[&Checked]) -> Option<String> {
    let entries: Vec<&Checked> = outdated
        .iter()
        .copied()
        .filter(|entry| entry.section == section)
        .collect();

    let alias_width = entries
        .iter()
        .map(|entry| entry.alias.chars().count())
        .max()?;
    let spec_width = entries
        .iter()
        .map(|entry| entry.spec.chars().count())
        .max()?;

    let mut block = format!("[{}]\n", section_key(section));

    for entry in entries {
        let note = match entry.status {
            Status::Held => "  (held by a range or a pin)".to_string(),
            Status::Blocked(realm) => format!("  (now a {} package)", label(realm)),
            Status::Current | Status::Upgradable => String::new(),
        };

        block.push_str(&format!(
            "  {:<alias_width$}  {:<spec_width$}  -> {}{note}\n",
            entry.alias, entry.spec, entry.latest
        ));
    }

    Some(block)
}

/// Only suggests `waldo upgrade` when it would actually do something.
fn next_step(outdated: &[&Checked]) -> Option<String> {
    let blocked: Vec<&str> = outdated
        .iter()
        .filter(|entry| matches!(entry.status, Status::Blocked(_)))
        .map(|entry| entry.alias.as_str())
        .collect();

    if !blocked.is_empty() {
        return Some(format!(
            "`waldo upgrade` will refuse to run until you pin or move {}\n",
            blocked.join(", ")
        ));
    }

    let upgradable = outdated
        .iter()
        .filter(|entry| entry.status == Status::Upgradable)
        .count();

    match upgradable {
        0 => None,
        count => Some(format!("run `waldo upgrade` to move {count} of them\n")),
    }
}
