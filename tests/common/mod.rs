#![allow(dead_code)]

use std::str::FromStr;

use libwally::package_name::PackageName;
use toml_edit::DocumentMut;

pub const FIXTURE: &str = r#"# Example game. Keep [dependencies] sorted, everything else is append-only.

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
"#;

/// Every alias here is one `derive` would never produce, so a lookup that
/// matched on the alias instead of the package name would miss all of them.
pub const HAND_NAMED: &str = r#"[package]
name = "morgann1/example"
version = "0.1.0"
registry = "https://github.com/UpliftGames/wally-index"
realm = "shared"

[dependencies]
my_promise = "evaera/promise@4.0.0"
signal = "sleitnick/signal@2.0.3"
"#;

pub fn fixture() -> DocumentMut {
    FIXTURE.parse().unwrap()
}

pub fn hand_named() -> DocumentMut {
    HAND_NAMED.parse().unwrap()
}

pub fn name(raw: &str) -> PackageName {
    PackageName::from_str(raw).unwrap()
}
