use libwally::manifest::Realm;
use waldo::edit::{self, Added, Naming};

mod common;
use common::{FIXTURE, HAND_NAMED, fixture, hand_named};

#[test]
fn the_alias_is_reused_even_when_the_caller_picks_another() {
    let mut doc = fixture();

    let outcome = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Derived("RoactRenderer"),
        "roblox/roact@1.5.0",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Updated {
            alias: "Roact".to_string(),
            from: "roblox/roact@1.4.4".to_string(),
        }
    );
    assert!(doc.to_string().contains(r#"Roact = "roblox/roact@1.5.0""#));
    assert!(!doc.to_string().contains("RoactRenderer"));
}

#[test]
fn an_alias_collision_is_an_error() {
    let mut doc = fixture();

    let error = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Derived("Roact"),
        "someone/roact@1.0.0",
    )
    .unwrap_err()
    .to_string();

    assert!(error.contains("`Roact`"), "{error}");
    assert!(error.contains("roblox/roact@1.4.4"), "{error}");
    assert_eq!(doc.to_string(), FIXTURE);
}

#[test]
fn an_explicit_alias_is_used_verbatim() {
    let mut doc = fixture();

    let outcome = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Explicit("profile_store"),
        "lm-loleris/profilestore@1.0.3",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Inserted {
            alias: "profile_store".to_string()
        }
    );
    assert!(
        doc.to_string()
            .contains(r#"profile_store = "lm-loleris/profilestore@1.0.3""#)
    );
}

#[test]
fn an_explicit_alias_refuses_to_rename_an_existing_entry() {
    let mut doc = fixture();

    let error = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Explicit("RoactCompat"),
        "roblox/roact@1.5.0",
    )
    .unwrap_err()
    .to_string();

    assert!(
        error.contains("already in `[dependencies]` as `Roact`"),
        "{error}"
    );
    assert!(error.contains("RoactCompat"), "{error}");
    assert_eq!(doc.to_string(), FIXTURE);
}

#[test]
fn an_explicit_alias_matching_the_existing_one_still_updates() {
    let mut doc = fixture();

    let outcome = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Explicit("Roact"),
        "roblox/roact@1.5.0",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Updated {
            alias: "Roact".to_string(),
            from: "roblox/roact@1.4.4".to_string(),
        }
    );
}

#[test]
fn an_explicit_alias_still_collides_with_another_package() {
    let mut doc = fixture();

    let error = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Explicit("Promise"),
        "someone/else@1.0.0",
    )
    .unwrap_err()
    .to_string();

    assert!(error.contains("`Promise`"), "{error}");
    assert_eq!(doc.to_string(), FIXTURE);
}

#[test]
fn a_hand_named_alias_is_found_by_package_name() {
    let mut doc = hand_named();

    let outcome = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Derived("Promise"),
        "evaera/promise@4.1.0",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Updated {
            alias: "my_promise".to_string(),
            from: "evaera/promise@4.0.0".to_string(),
        }
    );
    assert!(
        doc.to_string()
            .contains(r#"my_promise = "evaera/promise@4.1.0""#)
    );
    assert!(!doc.to_string().contains("Promise ="));
}

#[test]
fn a_hand_named_alias_is_not_duplicated_at_the_same_version() {
    let mut doc = hand_named();

    let outcome = edit::add(
        &mut doc,
        Realm::Shared,
        Naming::Derived("Signal"),
        "sleitnick/signal@2.0.3",
    )
    .unwrap();

    assert_eq!(
        outcome,
        Added::Unchanged {
            alias: "signal".to_string()
        }
    );
    assert_eq!(doc.to_string(), HAND_NAMED);
}
