mod config_common;

use std::cell::Cell;
use std::sync::atomic::Ordering;

use config_common::*;
use peroun_config::{ItemKind, Level};
use peroun_lib::config::move_key::{after_write, after_write_failed, before_write, move_key_with};
use peroun_lib::config::previews::Held;
use peroun_lib::config::types::{ConfigDeps, ConfigEntry, NoKeys, Written};
use peroun_lib::config::watch::Watch;

const NOT_AVAILABLE: &str = "Not available yet";

fn quiet(_: &Written) {}

#[test]
fn lane_d_stubs() {
    let w = World::new();
    let user = w.settings_of("user");
    put(
        &user,
        "{ \"env\": { \"ANTHROPIC_API_KEY\": \"sk-fake-not-real-0000\" } }\n",
    );
    let item = w.user_settings_id();
    let deps = ConfigDeps {
        env: &w.env,
        known: &w.known,
        state: &w.state,
        viewer: &w.viewer,
        consent: &w.consent,
        live: &[],
        announce: &quiet,
        now_ms: w.now.load(Ordering::SeqCst),
        keys: &NoKeys,
    };
    assert_eq!(
        move_key_with(&deps, &item, "ANTHROPIC_API_KEY", "Fake moved key").err(),
        Some(NOT_AVAILABLE.to_string())
    );

    let held = Held {
        entry: ConfigEntry {
            path: user.clone(),
            level: Level::User,
            kind: ItemKind::Settings,
            folder: None,
        },
        base_hash: hash_of(&user),
        bytes: Some(b"{}\n".to_vec()),
        then: None,
    };
    let old = std::fs::read(&user).unwrap();
    assert_eq!(before_write(&deps, &held, Some(&old)), Ok(()));
    assert_eq!(before_write(&deps, &held, None), Ok(()));
    assert_eq!(
        after_write_failed(&deps, &held, "Fake write error".to_string()),
        "Fake write error"
    );
    assert_eq!(after_write(&deps, &held), None);

    let watch = Watch::new();
    watch.wrote(&user);
    let posted = Cell::new(0);
    let post = |_: &str, _: &str| posted.set(posted.get() + 1);
    watch.poll_with(&w.env, &w.known, &[], &post);
    assert_eq!(posted.get(), 0);
    w.state.watch.wrote(&user);
    w.state.watch.poll_with(&w.env, &w.known, &[], &post);
    assert_eq!(posted.get(), 0);
    assert!(w.consent.asked_nothing());
}
