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

pub fn fixture() -> DocumentMut {
    FIXTURE.parse().unwrap()
}

pub fn name(raw: &str) -> PackageName {
    PackageName::from_str(raw).unwrap()
}
