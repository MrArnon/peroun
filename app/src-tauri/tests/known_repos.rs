use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::usable_repos;

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn drops_missing_and_temporary_folders() {
    let base = tempfile::tempdir().expect("tempdir");
    let temp_root = base.path().join("scratch");
    let real_root = base.path().join("work");
    fs::create_dir_all(temp_root.join("nested")).expect("mkdir");
    fs::create_dir_all(&real_root).expect("mkdir");
    let real = real_root.join("alpha");
    fs::create_dir_all(&real).expect("mkdir");
    let temp_child = temp_root.join("nested");
    let missing = real_root.join("gone");
    let a_file = real_root.join("file.txt");
    fs::write(&a_file, "x").expect("write");

    let candidates = vec![
        s(&real),
        s(&missing),
        s(&temp_child),
        s(&temp_root),
        s(&a_file),
    ];
    let roots: Vec<PathBuf> = vec![temp_root.clone()];

    let kept = usable_repos(&candidates, &roots);

    assert_eq!(kept, vec![s(&real)]);
}

#[test]
fn keeps_recent_order() {
    let base = tempfile::tempdir().expect("tempdir");
    let temp_root = base.path().join("scratch");
    let work = base.path().join("work");
    fs::create_dir_all(&temp_root).expect("mkdir");
    let names = ["zeta", "alpha", "mid"];
    let mut candidates = Vec::new();
    for n in names {
        let p = work.join(n);
        fs::create_dir_all(&p).expect("mkdir");
        candidates.push(s(&p));
    }
    candidates.insert(1, s(&work.join("missing")));

    let kept = usable_repos(&candidates, &[temp_root]);

    let expected: Vec<String> = names.iter().map(|n| s(&work.join(n))).collect();
    assert_eq!(kept, expected);
}

#[test]
fn dialog_capability_granted() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities/default.json");
    let text = fs::read_to_string(path).expect("read default capability");
    let json: serde_json::Value = serde_json::from_str(&text).expect("valid json");
    let perms: Vec<String> = json["permissions"]
        .as_array()
        .expect("permissions array")
        .iter()
        .filter_map(|p| match p {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Object(o) => o
                .get("identifier")
                .and_then(|i| i.as_str())
                .map(str::to_owned),
            _ => None,
        })
        .collect();

    assert!(
        perms.iter().any(|p| p == "dialog:allow-open"),
        "missing dialog:allow-open; have {perms:?}"
    );
    assert!(
        !perms.iter().any(|p| p == "dialog:default"),
        "dialog:default is broader than needed"
    );
}
