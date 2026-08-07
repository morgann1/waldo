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
use waldo::{alias, edit, registry};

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
