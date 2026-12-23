use std::fs;

use peroun_lib::usable_repos;

#[test]
fn drops_recent_entries_under_temp_roots_and_missing_ones() {
    let base = tempfile::tempdir().expect("tempdir");
    let scratch = base.path().join("scratch");
    let kept = base.path().join("kept");
    fs::create_dir_all(scratch.join("a")).expect("mkdir");
    fs::create_dir_all(&kept).expect("mkdir");
    let s = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let input = vec![
        s(&scratch.join("a")),
        s(&base.path().join("deleted")),
        s(&kept),
    ];

    assert_eq!(usable_repos(&input, &[scratch]), vec![s(&kept)]);
}
