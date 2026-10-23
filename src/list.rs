use toml_edit::{DocumentMut, Item};

use crate::edit::{REALMS, section_key};

pub const EMPTY: &str = "no dependencies in wally.toml yet. `waldo add scope/name` puts one there";

pub fn render(doc: &DocumentMut) -> String {
    let mut sections = Vec::new();

    for realm in REALMS {
        let Some(table) = doc.get(section_key(realm)).and_then(Item::as_table) else {
            continue;
        };

        let entries: Vec<(&str, String)> = table
            .iter()
            .map(|(alias, item)| (alias, spec(item)))
            .collect();

        if entries.is_empty() {
            continue;
        }

        let width = entries
            .iter()
            .map(|(alias, _)| alias.chars().count())
            .max()
            .unwrap_or(0);

        let mut section = format!("[{}]\n", section_key(realm));

        for (alias, spec) in entries {
            section.push_str(&format!("  {alias:<width$}  {spec}\n"));
        }

        sections.push(section);
    }

    if sections.is_empty() {
        return format!("{EMPTY}\n");
    }

    sections.join("\n")
}

fn spec(item: &Item) -> String {
    match item.as_str() {
        Some(spec) => spec.to_string(),
        None => item.to_string().trim().to_string(),
    }
}
