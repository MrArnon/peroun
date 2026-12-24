use std::fs;

use xtask::packages::{ASSETS, TEMPLATES, asset_name, fill, parse_sums, write_all};

fn sums_for(version: &str) -> String {
    ASSETS
        .iter()
        .enumerate()
        .map(|(i, (_, pattern))| format!("{:064x}  {}\n", i + 1, asset_name(pattern, version)))
        .collect()
}

#[test]
fn sums_accept_sha256sum_output_and_reject_junk() {
    let sums = parse_sums(&format!(
        "{}  a.dmg\n{} *b.zip\n\n",
        "A".repeat(64),
        "b".repeat(64)
    ))
    .unwrap();
    assert_eq!(sums["a.dmg"], "a".repeat(64));
    assert_eq!(sums["b.zip"], "b".repeat(64));
    assert!(parse_sums("abc  a.dmg").is_err());
    assert!(parse_sums(&"a".repeat(64)).is_err());
}

#[test]
fn placeholders_are_filled_from_the_sums() {
    let sums = parse_sums(&sums_for("1.2.3")).unwrap();
    let out = fill(
        "v={{version}} {{sha256_macos_x64}} {{url_windows_setup}}",
        "1.2.3",
        &sums,
    )
    .unwrap();
    assert_eq!(
        out,
        format!(
            "v=1.2.3 {:064x} https://github.com/MrArnon/peroun/releases/download/v1.2.3/Peroun_1.2.3_x64-setup.exe",
            2
        )
    );
}

#[test]
fn a_missing_asset_or_unknown_placeholder_fails() {
    let sums = parse_sums(&sums_for("1.2.3")).unwrap();
    assert!(fill("{{sha256_macos_x64}}", "9.9.9", &sums).is_err());
    assert!(fill("{{sha256_linux_arm64}}", "1.2.3", &sums).is_err());
}

#[test]
fn every_template_fills_completely() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let sums_file = tmp.path().join("SHA256SUMS");
    fs::write(&sums_file, sums_for("0.4.1")).unwrap();
    let written = write_all(root, "0.4.1", &sums_file, &tmp.path().join("out")).unwrap();
    assert_eq!(written.len(), TEMPLATES.len());
    for path in written {
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("{{"), "{}", path.display());
        assert!(text.contains("0.4.1"), "{}", path.display());
    }
    let scoop = fs::read_to_string(tmp.path().join("out/scoop-bucket/bucket/peroun.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&scoop).unwrap();
    assert_eq!(json["version"], "0.4.1");
    assert!(write_all(root, "0.4.1; rm", &sums_file, tmp.path()).is_err());
}
