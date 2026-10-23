use std::str::FromStr;

use anyhow::{Context, Result, bail};
use libwally::manifest::Realm;
use libwally::package_name::PackageName;
use libwally::package_req::PackageReq;
use toml_edit::{DocumentMut, Item, Table};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    Inserted { alias: String },
    Updated { alias: String, from: String },
    Unchanged { alias: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removed {
    Removed { alias: String, emptied: bool },
    Missing,
}

/// Where an alias came from. A derived alias is a default we picked, so an
/// existing entry outranks it. An explicit one is an instruction, so a clash
/// with an existing entry is an error rather than something to quietly ignore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Naming<'a> {
    Derived(&'a str),
    Explicit(&'a str),
}

impl Naming<'_> {
    pub fn alias(&self) -> &str {
        match self {
            Naming::Derived(alias) | Naming::Explicit(alias) => alias,
        }
    }
}

/// Every realm, in the order a manifest conventionally lists its sections.
pub const REALMS: [Realm; 3] = [Realm::Shared, Realm::Server, Realm::Dev];

pub fn section_key(realm: Realm) -> &'static str {
    match realm {
        Realm::Shared => "dependencies",
        Realm::Server => "server-dependencies",
        Realm::Dev => "dev-dependencies",
    }
}

pub fn add(doc: &mut DocumentMut, realm: Realm, naming: Naming, spec: &str) -> Result<Added> {
    let req = PackageReq::from_str(spec)
        .with_context(|| format!("`{spec}` is not a valid `scope/name@version`"))?;

    let key = section_key(realm);
    let alias = naming.alias();
    let sorted = doc
        .get(key)
        .and_then(Item::as_table)
        .map(is_sorted)
        .unwrap_or(true);

    let table = section_mut(doc, key)?;

    if let Some(existing) = alias_of(table, req.name()) {
        if let Naming::Explicit(wanted) = naming
            && existing != wanted
        {
            bail!(
                "`{}` is already in `[{key}]` as `{existing}`. Remove it first if you want it \
                 called `{wanted}`, because renaming it here would move the line.",
                req.name()
            );
        }

        let from = spec_at(table, &existing);

        if from == spec {
            return Ok(Added::Unchanged { alias: existing });
        }

        respec(table, &existing, spec);
        return Ok(Added::Updated {
            alias: existing,
            from,
        });
    }

    if table.contains_key(alias) {
        let taken = spec_at(table, alias);
        bail!("`{alias}` in `[{key}]` is already `{taken}`, so `{spec}` needs a different alias");
    }

    table[alias] = toml_edit::value(spec);

    if sorted {
        table.sort_values();
    }

    Ok(Added::Inserted {
        alias: alias.to_string(),
    })
}

pub fn remove(doc: &mut DocumentMut, realm: Realm, name: &PackageName) -> Result<Removed> {
    let key = section_key(realm);

    let Some(table) = doc.get_mut(key).and_then(Item::as_table_mut) else {
        return Ok(Removed::Missing);
    };

    let Some(alias) = alias_of(table, name) else {
        return Ok(Removed::Missing);
    };

    table.remove(&alias);

    let emptied = table.is_empty();
    if emptied {
        doc.remove(key);
    }

    Ok(Removed::Removed { alias, emptied })
}

fn section_mut<'a>(doc: &'a mut DocumentMut, key: &str) -> Result<&'a mut Table> {
    if doc.get(key).is_none() {
        let mut table = Table::new();

        // A table built from scratch renders flush against whatever precedes it.
        // The blank line is what makes a created section look hand-written.
        table.set_implicit(false);
        table.decor_mut().set_prefix("\n");

        doc.insert(key, Item::Table(table));
    }

    doc[key]
        .as_table_mut()
        .with_context(|| format!("`{key}` in this manifest is not a table"))
}

fn alias_of(table: &Table, name: &PackageName) -> Option<String> {
    table.iter().find_map(|(alias, item)| {
        let existing = PackageReq::from_str(item.as_str()?).ok()?;
        (existing.name() == name).then(|| alias.to_string())
    })
}

fn spec_at(table: &Table, alias: &str) -> String {
    table
        .get(alias)
        .and_then(Item::as_str)
        .unwrap_or_default()
        .to_string()
}

pub fn respec(table: &mut Table, alias: &str, spec: &str) {
    // Assigning a fresh value drops the decor, which is where the user's column
    // alignment and trailing comment live. Carry it across by hand.
    let decor = table
        .get(alias)
        .and_then(Item::as_value)
        .map(|value| value.decor().clone());

    table[alias] = toml_edit::value(spec);

    if let (Some(decor), Some(value)) = (decor, table[alias].as_value_mut()) {
        *value.decor_mut() = decor;
    }
}

fn is_sorted(table: &Table) -> bool {
    let aliases: Vec<&str> = table.iter().map(|(alias, _)| alias).collect();
    aliases.windows(2).all(|pair| pair[0] <= pair[1])
}
