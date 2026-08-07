# Waldo

Waldo is a friendlier front-end for [Wally](https://github.com/UpliftGames/wally), the Roblox package manager. Wally can install what a manifest already lists; it has no way to *add* something to that manifest. Every new dependency is a hand-edit to `wally.toml`. Waldo closes that gap.

The headline is `waldo add roblox/react` — resolve the latest compatible version, write it into the right section of `wally.toml`, and install. `-S` puts it in `[server-dependencies]` instead, because Wally distinguishes server code from shared code and that distinction is worth keeping cheap to express.

You can think of Waldo as npm's ergonomics over Wally's semantics.

## What makes Waldo Waldo?

Four things we don't compromise on.

### 1. We do not rewrite Wally

This is the whole premise. Wally already solves version resolution, registry auth, the index protocol, lockfile semantics, package extraction, and realm validation. Those are hard, they are correct, and they are not our problem. Waldo owns exactly one thing Wally lacks: turning a package name a human typed into a correct manifest edit.

When you need Wally behavior, delegate to Wally. Do not reimplement resolution "just for `add`". If you find yourself writing a semver resolver, a registry client, or a zip extractor, stop and ask whether Wally already has it.

### 2. A manifest is a human document

`wally.toml` is written by people. It has comments, alignment, section ordering, and blank lines that mean something to whoever put them there. Wally's own README says as much.

A `waldo add` that reformats the file, drops a comment, or reorders sections is a broken `waldo add`, even if the resulting TOML parses and installs. Round-trip fidelity is the feature. Parse-and-reserialize is not acceptable — use a format-preserving editor (`toml_edit`), and diff before and after on a manifest full of comments to prove it.

### 3. Wally compatibility is non-negotiable

A project touched by Waldo must remain a completely ordinary Wally project. Plain `wally install` has to work on it. Someone with no idea Waldo exists must be able to check out the repo and get the same result.

That means: no `waldo.toml`, no extra lockfile, no sidecar state, no proprietary fields. We write the files Wally already defines, in the format Wally already reads. If a feature can't be expressed in stock `wally.toml`, the feature is wrong.

### 4. Realms are a correctness feature, not a flag

Wally has `shared` and `server` realms so that server-only code never replicates to clients. Putting a package in the wrong section is a real bug with real consequences — leaked server logic, or a runtime failure when shared code requires something that isn't there.

`-S` is short because it should be easy to reach for, not because it's a minor detail. When the requested realm and the package's declared realm disagree, that is an error worth stopping on, not a warning to bury.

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
- **scope/name** means a package's registry identity, always lowercase, e.g. `roblox/react`.
- **alias** means the key on the left of a dependency line — the name the user's Luau code will `require`. Conventionally PascalCase (`React = "roblox/react@17.0.1"`).
- **realm** means `shared`, `server`, or `dev`. It maps to which manifest section a dependency lands in, and Wally enforces which realms may depend on which.
- **section** means `[dependencies]`, `[server-dependencies]`, or `[dev-dependencies]`.
- **index** means the git repository holding package metadata, default `UpliftGames/wally-index`.
- **registry** means the API serving package contents and metadata.

## Hit every surface

Before calling an `add`-shaped change done, walk this list and say which entries applied:

- **All three sections.** `[dependencies]`, `[server-dependencies]`, `[dev-dependencies]`. A flag that works for one and silently no-ops for another is the most likely defect in this codebase.
- **The missing-section case.** The target section frequently does not exist yet. Creating it correctly — right position, right spacing, not jammed against the previous block — is part of the feature, not an edge case.
- **The already-present case.** Adding a package that's already listed should update the version or tell the user it's current. It must not produce a duplicate key, which is invalid TOML and will break `wally install` for them.
- **Version requests.** `waldo add roblox/react@17.0.1` and a bare `waldo add roblox/react` are different paths. So is a package that doesn't exist, and a version that doesn't exist.
- **Alias collisions.** Two packages can derive the same PascalCase alias. Decide what happens before you ship the derivation.
- **Existing ordering.** A section already sorted alphabetically stays sorted. A section that isn't gets an append. Detect, don't impose.
- **Reverse states.** If you added a way in, add the way out. `add` implies `remove`, and `remove` has to clean up an emptied section sensibly.
- **The install step.** Every path that mutates the manifest ends by handing off to Wally. A successful edit followed by a failed install is not a success — say which half worked.

## Working with Wally

Wally builds a `libwally` lib target alongside its binary, and `src/lib.rs` exports what we need publicly: `manifest`, `package_name`, `package_req`, `package_index`, `package_source`, `resolution`, `installation`, `lockfile`, and `pub use commands::*`. A git dependency is the intended route. It is MPL-2.0 — linking is fine, but anything we modify from their tree stays MPL, so keep our code in our files.

**Read through Wally, write through `toml_edit`.** This is the load-bearing detail. `libwally::manifest::Manifest` deserializes with `toml::from_str`, so it is lossy — it will happily parse a manifest and cannot reproduce it. Use it to *read*, *validate*, and *resolve*. Never use it to write. The write path is our own `toml_edit` document, edited in place, and the two must never be confused.

Things to delegate rather than rebuild:

- `Realm::is_dependency_valid(dep_type, dep_realm)` already encodes the legality rules. Call it. Do not hand-roll realm checks.
- `package_req` and `package_name` already parse `scope/name@version-req` with the right rules. Parse user input through them so our errors match Wally's.
- `resolution` and `package_index` already talk to the index. That's how `add` learns the latest version.

Note the realm model is wider than Wally's README suggests: the enum is `Server`, `Shared`, **and** `Dev`. Trust the source over the docs.

Wally's own issue [#74](https://github.com/UpliftGames/wally/issues/74) asks for exactly this command, explicitly modeled on `cargo-edit`, and adds one requirement worth honoring: if a section is already in alphabetical order, keep it that way. If it isn't, append. Read that issue before designing the edit behavior.

## Where code lives

TBD

## Verifying

- Smallest proof that the change works. Targeted `cargo test` for what you touched, plus `cargo clippy` and `cargo fmt --check` on the same scope.
- **Manifest edits need fixture tests.** A realistic `wally.toml` with comments, mixed section ordering, and unusual spacing, asserted byte-for-byte after the edit. Snapshot tests are a good fit. Round-trip fidelity is not something you can eyeball.
- **Do not hit the live registry in tests.** Fake the resolver. A test suite that needs the network is a test suite that fails on a plane.
- Don't reach for `cargo build --release` or repo-wide sweeps unless asked.

## Taste

- Complexity belongs at the Wally boundary. The CLI stays thin, the manifest editor stays pure.
- Error messages are the product. A user typing `waldo add roblox/ract` should be told the package wasn't found and what to try, not handed a resolver backtrace. `anyhow` context on the way up, human sentences at the top.
- Don't add a dependency Wally already pulls in a different version of, without a reason.
- No configuration knobs until someone asks twice. Every flag is a surface that has to work in all three sections.
- Comments explain why a thing exists, not what the line does. Manifest-editing code is the exception — the non-obvious formatting constraints there deserve a note.

## Pull requests

- Never open a PR unless explicitly asked.
- Conventional commit titles, plain language: `feat(add): -S writes to server-dependencies`.
- Body: the problem in a sentence or two, then how you fixed it.
- One concern per PR. If the description says "also", split it.
- Anything touching manifest output gets a before/after of a real `wally.toml` in the description.
