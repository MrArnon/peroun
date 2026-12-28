use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;
use tauri::test::mock_builder;

// The gate's own run builds with `TAURI_CONFIG` naming the page alone; only that build embeds
// and marks the page, so a plain build serves no policy to read.
const PRODUCTION_FORM: bool = option_env!("TAURI_CONFIG").is_some();

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn served(context: tauri::Context<tauri::test::MockRuntime>) -> String {
    let app = mock_builder().build(context).expect("the mock app builds");
    let asset = app
        .asset_resolver()
        .get("index.html".into())
        .expect("index.html is served");
    asset.csp_header.expect("index.html carries a policy")
}

fn control_policy() -> String {
    served(tauri::generate_context!(
        "tests/page-policy-control/tauri.conf.json",
        test = true
    ))
}

fn app_policy() -> String {
    served(tauri::generate_context!("tauri.conf.json", test = true))
}

fn directives(policy: &str) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for directive in policy.split(';') {
        let mut words = directive.split_whitespace().map(str::to_string);
        if let Some(name) = words.next() {
            assert!(
                out.insert(name.clone(), words.collect::<Vec<_>>())
                    .is_none(),
                "{name} appears twice in {policy}"
            );
        }
    }
    out
}

fn sources<'a>(map: &'a BTreeMap<String, Vec<String>>, name: &str) -> &'a [String] {
    map.get(name)
        .unwrap_or_else(|| panic!("no {name} in {map:?}"))
}

fn is_nonce(source: &str) -> bool {
    source.starts_with("'nonce-")
}

fn skipped(name: &str) -> bool {
    if !PRODUCTION_FORM {
        eprintln!("{name}: runs in the gate's page policy run only");
    }
    !PRODUCTION_FORM
}

#[test]
fn page_policy_keeps_inline_styles() {
    if skipped("page_policy_keeps_inline_styles") {
        return;
    }
    let control = directives(&control_policy());
    let control_styles = sources(&control, "style-src");
    assert!(
        control_styles.iter().any(|s| is_nonce(s)),
        "the control was not built in production form: {control_styles:?}"
    );

    let header = app_policy();
    let app = directives(&header);
    let styles = sources(&app, "style-src");
    assert!(styles.iter().any(|s| s == "'self'"), "{styles:?}");
    assert!(styles.iter().any(|s| s == "'unsafe-inline'"), "{styles:?}");
    assert!(!styles.iter().any(|s| is_nonce(s)), "{styles:?}");

    let out = manifest().join("../../target/served-policy.txt");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    std::fs::write(&out, &header).unwrap();
    assert_eq!(std::fs::read_to_string(&out).unwrap(), header);
}

#[test]
fn script_policy_is_unchanged() {
    if skipped("script_policy_is_unchanged") {
        return;
    }
    let control = directives(&control_policy());
    let app = directives(&app_policy());
    let scripts = sources(&app, "script-src");
    assert!(scripts.iter().any(|s| s == "'self'"), "{scripts:?}");
    for source in scripts {
        assert!(
            source == "'self'" || source.starts_with("'sha256-") || is_nonce(source),
            "script-src holds {source}"
        );
    }
    for word in ["'unsafe-inline'", "'unsafe-eval'"] {
        assert!(
            !scripts.iter().any(|s| s == word),
            "script-src holds {word}"
        );
    }
    let erase = |list: &[String]| -> Vec<String> {
        let mut out: Vec<String> = list
            .iter()
            .map(|s| {
                if is_nonce(s) {
                    "'nonce-'".to_string()
                } else {
                    s.clone()
                }
            })
            .collect();
        out.sort();
        out
    };
    assert_eq!(erase(scripts), erase(sources(&control, "script-src")));
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                assert!(out.pop(), "{} leaves the root", path.display());
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn is_relative_path(dir: &Path, text: &str) -> bool {
    if text.contains("://") || Path::new(text).is_absolute() {
        return false;
    }
    text.starts_with("./") || text.starts_with("../") || dir.join(text).exists()
}

fn resolve_paths(value: &mut Value, dir: &Path) {
    match value {
        Value::String(text) if is_relative_path(dir, text) => {
            *text = normalize(&dir.join(&*text)).to_string_lossy().into_owned();
        }
        Value::Array(items) => items.iter_mut().for_each(|v| resolve_paths(v, dir)),
        Value::Object(map) => map.values_mut().for_each(|v| resolve_paths(v, dir)),
        _ => {}
    }
}

fn read_config(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap();
    let mut value: Value = serde_json::from_str(&text).unwrap();
    resolve_paths(&mut value, path.parent().unwrap());
    value
}

#[test]
fn page_policy_control_matches_the_config() {
    let mut app = read_config(&manifest().join("tauri.conf.json"));
    let control = read_config(&manifest().join("tests/page-policy-control/tauri.conf.json"));

    let security = app["app"]["security"]
        .as_object_mut()
        .expect("the app's config has app.security");
    let key = security
        .remove("dangerousDisableAssetCspModification")
        .expect("the app's config sets dangerousDisableAssetCspModification");
    assert_eq!(key, serde_json::json!(["style-src"]));
    assert!(
        control["app"]["security"]
            .get("dangerousDisableAssetCspModification")
            .is_none(),
        "the control sets the key"
    );
    assert_eq!(control, app);
}
