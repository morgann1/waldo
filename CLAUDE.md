# Waldo

Waldo is a friendlier front-end for [Wally](https://github.com/UpliftGames/wally), the Roblox package manager. Wally installs what a manifest already lists. It has no way to add something to that manifest, so every new dependency is a hand-edit to `wally.toml`. Waldo closes that gap.

The headline command is `waldo add roblox/react`. It resolves the latest compatible version and writes it into the right section of `wally.toml`. It stops there. Installing is the user's business, and plenty of projects already wrap `wally install` in a build step of their own. `-S` targets `[server-dependencies]` instead, because Wally separates server code from shared code and that separation is worth keeping cheap to express.

You can think of Waldo as npm's ergonomics over Wally's semantics.

## What makes Waldo Waldo?

Four things we never compromise on.

### 1. We do not rewrite Wally

This is the whole premise. Wally already solves version resolution, registry auth, the index protocol, lockfile semantics, package extraction, and realm validation. Those problems are hard, the answers are correct, and they are not ours to own a second time. Waldo owns the one thing Wally lacks: turning a package name a human typed into a correct manifest edit.

Delegate to Wally whenever you need Wally behavior. Never reimplement resolution just for `add`. If you find yourself writing a semver resolver, a registry client, or a zip extractor, stop and go find it in `libwally`. A second resolver is a second set of bugs.

### 2. A manifest is a human document

`wally.toml` is written by people. It carries comments, alignment, section order, and blank lines that mean something to whoever put them there. Wally's own README says as much.

A `waldo add` that reformats the file, drops a comment, or reorders sections is broken, even when the output parses and installs cleanly. Round-trip fidelity is the feature. Never parse and reserialize. Edit in place with `toml_edit`, then diff a comment-heavy manifest before and after to prove it.

### 3. Wally compatibility is not negotiable

A project Waldo has touched stays an ordinary Wally project. Plain `wally install` works on it. Someone who has never heard of Waldo checks out the repo and gets the same result.

No `waldo.toml`. No second lockfile. No sidecar state. No proprietary fields. We write the files Wally defines, in the format Wally reads. A feature that cannot be expressed in stock `wally.toml` is the wrong feature.

### 4. Realms are a correctness feature, not a flag

Wally separates the `shared`, `server`, and `dev` realms so that server code never replicates to clients. A package in the wrong section is a real bug with real consequences: leaked server logic, or a runtime failure when shared code requires something that is not there.

`-S` is short because it should be easy to reach for, not because it is a small detail. When the requested realm and the package's declared realm disagree, stop. Never soften that into a warning.

## A note from morgann1

I like ambitious ideas, simple systems, and software that feels obvious. Do not preserve complexity just because it already exists. Do not introduce machinery because it looks architecturally impressive. Understand the real constraint, then fight for the smallest model that makes the correct behavior unsurprising.

Channel both "measure twice, cut once" and "yagni". Fight scope creep. Try to honor the dev's intent in both a minimal and realistic fashion.

The rest of this document is meant to help you navigate the codebase and make changes effectively. Think of these instructions less as "hard rules", more as "good defaults". The developer's preferences should be able to override anything here.

## A small glossary

Wally's vocabulary is specific and we inherit all of it. Use these words to mean these things:

- **you** means the agent reading this file and changing Waldo.
- **we, us, maintainer** means morgann1 and the people building Waldo. These are who you are talking to now.
- **user** means someone running the `waldo` CLI on their Roblox project.
- **manifest** means `wally.toml`, the human-authored package file.
- **lockfile** means `wally.lock`, tool-authored, never hand-edited.
- **scope/name** means a package's registry identity, always lowercase, such as `roblox/react`.
- **alias** means the key on the left of a dependency line, the name the user's Luau code will `require`. Conventionally PascalCase (`React = "roblox/react@17.0.1"`).
- **realm** means `shared`, `server`, or `dev`. It decides which manifest section a dependency lands in, and Wally enforces which realms may depend on which.
- **section** means `[dependencies]`, `[server-dependencies]`, or `[dev-dependencies]`.
- **index** means the git repository holding package metadata, default `UpliftGames/wally-index`.
- **registry** means the API serving package contents and metadata.

## The four ways to hurt yourself

1. **Rewriting a manifest you were asked to edit.** You are writing to a file the user cares about and probably has not committed. Read it, edit in place with a format-preserving writer, and never rebuild it from a parsed model. If an edit fails halfway, the file on disk is still the original.
2. **Guessing a realm.** Never infer a realm from a package name. Never fall back to `shared` because metadata was unavailable. Fail with a message naming what you could not confirm.
3. **Hand-writing the lockfile.** `wally.lock` is Wally's output. Waldo edits the manifest and leaves the lock untouched, because the user's own install regenerates it. Writing lock entries ourselves means owning checksums and transitive resolution, which is exactly what point 1 above rules out.
4. **Publishing from a test.** `wally publish` and `wally login` touch a real registry and real credentials. Nothing in this repo invokes them without an explicit ask.

## Hit every surface

Before calling an `add`-shaped change done, walk this list and say which entries applied:

- **All three sections.** `[dependencies]`, `[server-dependencies]`, `[dev-dependencies]`. A flag that works for one and silently no-ops for another is the likeliest defect in this codebase.
- **Missing sections.** The target section often does not exist yet. Creating it in the right position with the right spacing is part of the feature, not an edge case.
- **Duplicate keys.** Adding a package that is already listed updates the version or reports it current. A duplicate key is invalid TOML and breaks `wally install` for the user.
- **Version requests.** `waldo add roblox/react@17.0.1` and a bare `waldo add roblox/react` are different paths. So is a package that does not exist, and a version that does not exist.
- **Alias collisions.** Two packages can derive the same PascalCase alias. Decide what happens before shipping the derivation.
- **Existing order.** A section already sorted alphabetically stays sorted. A section that is not gets an append. Detect, do not impose.
- **Reverse states.** If you added a way in, add the way out. `add` implies `remove`, and `remove` tidies up a section it just emptied. An `add` without a `remove` is half a feature.
- **The stopping point.** Waldo writes the manifest and ends. Never shell out to `wally install`, and never touch `wally.lock`. A user whose build step already installs gets a second install they did not ask for, at a moment they did not choose.

## Working with Wally

Wally builds a `libwally` lib target beside its binary, and `src/lib.rs` exports what we need: `manifest`, `package_name`, `package_req`, `package_index`, `package_source`, and `resolution`. It exports `installation`, `lockfile`, and `pub use commands::*` as well. We use none of those three. A git dependency is the route. Wally is MPL-2.0, so linking is fine, but anything we modify from their tree stays MPL. Keep our code in our files.

Linking `libwally` compiles every module it ships, `installation` included. That module calls `tokio::runtime::Builder::new_multi_thread()`, and Wally's own `tokio` entry never enables the feature behind it. Their build survives because a workspace sibling turns it on for them. We do not pull that sibling in, so `waldo` enables `rt-multi-thread` itself. Drop that dependency and the build fails inside Wally, not inside our code.

**Read through Wally, write through `toml_edit`.** This detail is load-bearing. `libwally::manifest::Manifest` deserializes with `toml::from_str`, so it is lossy: it will parse a manifest happily and cannot reproduce it. Use it to read, to validate, and to resolve. Never use it to write. The write path is our own `toml_edit` document, edited in place. Never let the two paths meet.

Delegate these rather than rebuild them:

- `Realm::is_dependency_valid(dep_type, dep_realm)` already encodes the legality rules. Call it. Never hand-roll a realm check.
- `package_req` and `package_name` already parse `scope/name@version-req` correctly. Put user input through them so our errors match Wally's.
- `resolution` and `package_index` already talk to the index. That is how `add` learns the latest version.

The realm model is wider than Wally's README suggests. The enum is `Server`, `Shared`, and `Dev`. Trust the source over the docs.

Wally's own issue [#74](https://github.com/UpliftGames/wally/issues/74) asks for this exact command, modeled on `cargo-edit`, and adds one requirement worth honoring: a section already in alphabetical order stays that way. Read it before designing the edit behavior.

## Where code lives

TBD

## Verifying

- Smallest proof that the change works. Targeted `cargo test` for what you touched, plus `cargo clippy` and `cargo fmt --check` on the same scope.
- **Manifest edits need fixture tests.** A realistic `wally.toml` with comments, mixed section order and odd spacing, asserted byte-for-byte after the edit. Snapshot tests fit well here. Round-trip fidelity is not something you can eyeball.
- **Never hit the live registry in tests.** Fake the resolver. A test suite that needs the network is a test suite that fails on a plane.
- Do not reach for `cargo build --release` or repo-wide sweeps unless I ask.

## Taste

- Complexity belongs at the Wally boundary. The CLI stays thin. The manifest editor stays pure.
- Error messages are the product. A user who types `waldo add roblox/ract` gets told the package was not found and what to try instead, not a resolver backtrace. `anyhow` context on the way up, human sentences at the top.
- Never pin a dependency at a version that fights the one Wally already pulls in.
- No configuration knobs until someone asks twice. Every flag is a surface that has to work in all three sections.
- Comments explain why a thing exists, not what a line does. Manifest-editing code is the exception: the formatting constraints there are not obvious and deserve a note.
- If a rule here fights the task in front of you, say so loudly and get a decision before breaking it.

## Pull requests

- Never open a PR unless I ask.
- Conventional commit titles, plain language: `feat(add): -S writes to server-dependencies`.
- Body: the problem in a sentence or two, then how you fixed it.
- One concern per PR. If the description says "also", split it.
- Anything touching manifest output shows a before and after of a real `wally.toml`.
