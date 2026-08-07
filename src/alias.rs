use anyhow::{Result, bail};
use libwally::package_name::PackageName;

/// Wally puts no constraints on an alias, but the user's Luau code has to
/// `require` it by name, so anything that is not an identifier is a trap.
pub fn validate(alias: &str) -> Result<()> {
    let mut chars = alias.chars();

    let starts_well = chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_');

    if !starts_well {
        bail!("`{alias}` cannot be an alias, because it has to start with a letter or `_`");
    }

    if let Some(bad) = chars.find(|char| !char.is_ascii_alphanumeric() && *char != '_') {
        bail!("`{alias}` cannot be an alias, because `{bad}` is not allowed in a Luau name");
    }

    Ok(())
}

pub fn derive(name: &PackageName) -> String {
    name.name()
        .split('-')
        .filter(|part| !part.is_empty())
        .map(capitalize)
        .collect()
}

fn capitalize(part: &str) -> String {
    let mut chars = part.chars();

    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    fn alias(raw: &str) -> String {
        derive(&PackageName::from_str(raw).unwrap())
    }

    #[test]
    fn a_plain_name_is_capitalized() {
        assert_eq!(alias("roblox/roact"), "Roact");
    }

    #[test]
    fn the_scope_is_not_part_of_the_alias() {
        assert_eq!(alias("jsdotlua/react"), "React");
    }

    #[test]
    fn hyphens_become_pascal_case() {
        assert_eq!(alias("roblox/roact-compat"), "RoactCompat");
    }

    #[test]
    fn an_underscore_is_not_a_legal_package_name() {
        assert!(PackageName::from_str("roblox/roact_compat").is_err());
    }

    #[test]
    fn digits_survive() {
        assert_eq!(alias("roblox/roact17"), "Roact17");
    }

    #[test]
    fn two_packages_can_collide() {
        assert_eq!(alias("roblox/roact"), alias("jsdotlua/roact"));
    }
}

#[cfg(test)]
mod validation {
    use super::*;

    #[test]
    fn identifiers_are_fine() {
        assert!(validate("ProfileStore").is_ok());
        assert!(validate("profile_store").is_ok());
        assert!(validate("_private").is_ok());
        assert!(validate("Roact17").is_ok());
    }

    #[test]
    fn a_leading_digit_is_not() {
        assert!(validate("17Roact").is_err());
    }

    #[test]
    fn punctuation_and_spaces_are_not() {
        assert!(validate("profile store").is_err());
        assert!(validate("profile-store").is_err());
        assert!(validate("").is_err());
    }
}
