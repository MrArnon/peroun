// The stubs of lane C; its first test author deletes this file.
#![allow(unused_imports)]

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use peroun_lib::config::overview::*;
use peroun_lib::config::types::*;
use peroun_paths::{Env, Os};

const NOT_AVAILABLE: &str = "Not available yet";

#[test]
fn lane_c_stubs_answer_not_available() {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let work = base.join("work");
    fs::create_dir_all(&work).unwrap();
    let scratch = base.join("everywhere");
    fs::create_dir_all(&scratch).unwrap();
    let env = Env {
        os: Os::Linux,
        home: base.join("home"),
        vars: HashMap::new(),
        path: Vec::new(),
    };
    let known = vec![work.clone()];
    let state = ConfigState::new(base.join("backups"), base.join("agent-config.json"));
    let profiles = [("p-fake-1".to_string(), "Fake profile".to_string())];
    let deps = OverviewDeps {
        env: &env,
        known: &known,
        ids: &state.ids,
        off: &state.off,
        live: &[],
        profiles: &profiles,
        scratch: &scratch,
        provenance: &|_: &Path| Err("Fake provenance error".to_string()),
    };
    let folder = work.to_string_lossy().into_owned();
    for f in [None, Some(folder.as_str())] {
        match overview_with(&deps, f) {
            Err(e) => assert_eq!(e, NOT_AVAILABLE),
            Ok(_) => panic!("overview_with is a stub until lane C"),
        }
        assert_eq!(stamps_with(&deps, f), Err(NOT_AVAILABLE.to_string()));
    }
}
