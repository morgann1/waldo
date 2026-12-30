use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};
use libwally::manifest::{MANIFEST_FILE_NAME, Manifest, Realm};
use libwally::package_name::PackageName;
use toml_edit::DocumentMut;
use waldo::edit::{Added, Naming, Removed, section_key};
use waldo::upgrade::Upgraded;
use waldo::{alias, edit, list, outdated, registry, upgrade};

#[derive(Parser)]
#[command(name = "waldo", version, about = "The add command Wally does not have")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Resolve a package and write it into wally.toml
    Add {
        /// scope/name, or scope/name@version
        package: String,

        /// Name the dependency yourself instead of deriving one
        #[arg(short = 'A', long = "as", value_name = "ALIAS")]
        alias: Option<String>,

        #[command(flatten)]
        realm: RealmFlags,
    },

    /// Take a package back out of wally.toml
    Remove {
        /// scope/name
        package: String,

        #[command(flatten)]
        realm: RealmFlags,
    },

    /// Show what wally.toml already depends on
    List,

    /// Show which dependencies have a newer release, without changing anything
    Outdated,

    /// Move every dependency in wally.toml to its newest release
    Upgrade,
}

#[derive(Args)]
struct RealmFlags {
    /// Target [server-dependencies]
    #[arg(short = 'S', long = "server")]
    server: bool,

    /// Target [dev-dependencies]
    #[arg(short = 'D', long = "dev", conflicts_with = "server")]
    dev: bool,
}

impl RealmFlags {
    fn realm(&self) -> Realm {
        if self.server {
            Realm::Server
        } else if self.dev {
            Realm::Dev
        } else {
            Realm::Shared
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    match Cli::parse().command {
        Command::Add {
            package,
            alias,
            realm,
        } => add(&package, alias.as_deref(), realm.realm()),
        Command::Remove { package, realm } => remove(&package, realm.realm()),
        Command::List => list(),
        Command::Outdated => outdated(),
        Command::Upgrade => upgrade(),
    }
}

fn add(package: &str, requested: Option<&str>, realm: Realm) -> Result<()> {
    let path = manifest_path()?;
    let mut doc = read(&path)?;

    let project = Manifest::load(project_dir(&path))?;
    let (name, wanted) = split(package)?;

    if let Some(requested) = requested {
        alias::validate(requested)?;
    }

    let derived = alias::derive(&name);
    let naming = match requested {
        Some(requested) => Naming::Explicit(requested),
        None => Naming::Derived(&derived),
    };

    let resolved = registry::resolve(&project.package.registry, &name, wanted.as_deref())?;
    registry::check_realm(realm, resolved.realm, &name)?;

    match edit::add(&mut doc, realm, naming, &resolved.spec)? {
        Added::Unchanged { alias } => {
            println!("{alias} is already {}", resolved.spec);
            return Ok(());
        }
        Added::Inserted { alias } => {
            fs::write(&path, doc.to_string())?;
            println!(
                "added {alias} = \"{}\" to [{}]",
                resolved.spec,
                section_key(realm)
            );
        }
        Added::Updated { alias, from } => {
            fs::write(&path, doc.to_string())?;
            println!("updated {alias} from {from} to {}", resolved.spec);
        }
    }

    println!("run `wally install` to fetch it");
    Ok(())
}

fn remove(package: &str, realm: Realm) -> Result<()> {
    let path = manifest_path()?;
    let mut doc = read(&path)?;

    let (name, _) = split(package)?;

    match edit::remove(&mut doc, realm, &name)? {
        Removed::Missing => {
            println!("`{name}` is not in [{}]", section_key(realm));
        }
        Removed::Removed { alias, emptied } => {
            fs::write(&path, doc.to_string())?;
            println!("removed {alias} from [{}]", section_key(realm));

            if emptied {
                println!("[{}] was left empty, so it went too", section_key(realm));
            }

            println!("run `wally install` to update Packages");
        }
    }

    Ok(())
}

fn list() -> Result<()> {
    let path = manifest_path()?;
    let doc = read(&path)?;

    print!("{}", list::render(&doc));
    Ok(())
}

fn outdated() -> Result<()> {
    let path = manifest_path()?;
    let doc = read(&path)?;

    let project = Manifest::load(project_dir(&path))?;
    let url = &project.package.registry;
    let index = registry::open(url)?;

    let checked = outdated::check(&doc, |name, wanted| {
        registry::resolve_in(&index, url, name, wanted)
    })?;

    print!("{}", outdated::render(&checked));
    Ok(())
}

fn upgrade() -> Result<()> {
    let path = manifest_path()?;
    let mut doc = read(&path)?;

    let project = Manifest::load(project_dir(&path))?;
    let url = &project.package.registry;
    let index = registry::open(url)?;

    let outcomes = upgrade::upgrade(&mut doc, |name| {
        registry::resolve_in(&index, url, name, None)
    })?;

    if outcomes.is_empty() {
        println!("{}", list::EMPTY);
        return Ok(());
    }

    let mut moved = false;

    for outcome in outcomes {
        match outcome {
            Upgraded::Moved { alias, from, to } => {
                moved = true;
                println!("updated {alias} from {from} to {to}");
            }
            Upgraded::Current { .. } => {}
            Upgraded::Held { alias, spec } => {
                println!("left {alias} at {spec}, because it is a range or a pin");
            }
            Upgraded::Ahead {
                alias,
                spec,
                latest,
            } => {
                println!("left {alias} at {spec}, which is newer than the latest release {latest}");
            }
        }
    }

    if !moved {
        println!("nothing to upgrade");
        return Ok(());
    }

    fs::write(&path, doc.to_string())?;
    println!("run `wally install` to fetch them");
    Ok(())
}

fn manifest_path() -> Result<PathBuf> {
    let path = env::current_dir()?.join(MANIFEST_FILE_NAME);

    if !path.is_file() {
        bail!("no {MANIFEST_FILE_NAME} here, so this is not a Wally project");
    }

    Ok(path)
}

fn project_dir(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new("."))
}

fn read(path: &Path) -> Result<DocumentMut> {
    let source =
        fs::read_to_string(path).with_context(|| format!("could not read {}", path.display()))?;

    source
        .parse()
        .with_context(|| format!("could not parse {}", path.display()))
}

fn split(package: &str) -> Result<(PackageName, Option<String>)> {
    match package.split_once('@') {
        Some((name, wanted)) if !wanted.trim().is_empty() => {
            Ok((PackageName::from_str(name)?, Some(wanted.to_string())))
        }
        Some(_) => bail!("`{package}` ends in `@` with no version after it"),
        None => Ok((PackageName::from_str(package)?, None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(package: &str) -> (String, Option<String>) {
        let (name, wanted) = split(package).unwrap();
        (name.to_string(), wanted)
    }

    #[test]
    fn a_bare_name_asks_for_no_particular_version() {
        assert_eq!(parts("roblox/roact"), ("roblox/roact".to_string(), None));
    }

    #[test]
    fn a_version_is_kept_as_the_user_typed_it() {
        assert_eq!(
            parts("roblox/roact@1.4.4"),
            ("roblox/roact".to_string(), Some("1.4.4".to_string()))
        );
    }

    #[test]
    fn a_range_survives_the_split() {
        assert_eq!(
            parts("roblox/roact@>=1.0.0, <2.0.0"),
            (
                "roblox/roact".to_string(),
                Some(">=1.0.0, <2.0.0".to_string())
            )
        );
    }

    #[test]
    fn a_trailing_at_is_an_error() {
        assert!(split("roblox/roact@").is_err());
        assert!(split("roblox/roact@   ").is_err());
    }

    #[test]
    fn a_name_without_a_scope_is_an_error() {
        assert!(split("roact").is_err());
    }

    #[test]
    fn realm_flags_pick_the_section() {
        let shared = RealmFlags {
            server: false,
            dev: false,
        };
        let server = RealmFlags {
            server: true,
            dev: false,
        };
        let dev = RealmFlags {
            server: false,
            dev: true,
        };

        assert_eq!(shared.realm(), Realm::Shared);
        assert_eq!(server.realm(), Realm::Server);
        assert_eq!(dev.realm(), Realm::Dev);
    }
}
