mod config_common;

use std::cell::Cell;
use std::path::Path;
use std::sync::atomic::Ordering;

use config_common::*;
use peroun_config::Level;
use peroun_lib::config::deleted::{deleted_with, restore_deleted_with};
use peroun_lib::config::rulings::{Rulings, ensure_with, record, refusal};
use peroun_lib::config::types::{
    ConfigDeps, ConfigProvenance, NoKeys, TEXT_OTHER_CONFIG_DIR, TEXT_SAME_FILE, Written,
};

const NOT_AVAILABLE: &str = "Not available yet";

fn quiet(_: &Written) {}

#[test]
fn lane_a_stubs() {
    let w = World::new();
    let user = w.settings_of("user");
    let project = w.settings_of("project");
    put(&user, "{}\n");
    put(&project, "{}\n");

    let rulings = Rulings::default();
    assert_eq!(refusal(&rulings, &user, Level::User), None);
    record(
        &rulings,
        Some(&w.project),
        &[
            (user.clone(), Level::User, TEXT_OTHER_CONFIG_DIR),
            (project.clone(), Level::Project, TEXT_SAME_FILE),
        ],
    );
    assert_eq!(refusal(&rulings, &user, Level::User), None);
    assert_eq!(refusal(&rulings, &project, Level::Project), None);

    let asked = Cell::new(0);
    let provenance = |_: &Path| -> Result<ConfigProvenance, String> {
        asked.set(asked.get() + 1);
        Err("fake: never asked".to_string())
    };
    ensure_with(&rulings, &w.roots(), &w.base, &provenance);
    assert_eq!(asked.get(), 0, "the stub asks nothing");
    assert_eq!(refusal(&rulings, &user, Level::User), None);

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
    assert!(deleted_with(&deps).unwrap().is_empty());
    assert_eq!(
        restore_deleted_with(&deps, "del-fake-1", "b-fake-1").err(),
        Some(NOT_AVAILABLE.to_string())
    );
    assert!(w.consent.asked_nothing());
}
