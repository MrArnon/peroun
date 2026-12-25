use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

const POLICY_0_6_1: &str = "default-src 'self'; img-src 'self' data: asset: http://asset.localhost; connect-src ipc: http://ipc.localhost; style-src 'self' 'unsafe-inline'; script-src 'self'";

fn directives(policy: &str) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for directive in policy.split(';') {
        let mut words = directive.split_whitespace().map(str::to_string);
        if let Some(name) = words.next() {
            assert!(
                out.insert(name.clone(), words.collect::<Vec<_>>())
                    .is_none(),
                "{name} appears twice"
            );
        }
    }
    out
}

fn configured_policy() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
    let config: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    config["app"]["security"]["csp"]
        .as_str()
        .expect("the CSP is one string")
        .to_string()
}

#[test]
fn csp_allows_blob_images_only() {
    let now = directives(&configured_policy());
    let before = directives(POLICY_0_6_1);
    assert_eq!(
        now.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>()
    );

    for (name, sources) in &now {
        for word in ["'unsafe-eval'", "'wasm-unsafe-eval'"] {
            assert!(!sources.iter().any(|s| s == word), "{name} holds {word}");
        }
        if name == "img-src" {
            continue;
        }
        assert!(!sources.iter().any(|s| s == "blob:"), "{name} holds blob:");
        assert_eq!(sources, &before[name], "{name} changed");
    }

    let images = &now["img-src"];
    assert_eq!(
        images.iter().filter(|s| *s == "blob:").count(),
        1,
        "{images:?}"
    );
    let mut rest: Vec<_> = images.iter().filter(|s| *s != "blob:").collect();
    let mut old: Vec<_> = before["img-src"].iter().collect();
    rest.sort();
    old.sort();
    assert_eq!(rest, old);
}
