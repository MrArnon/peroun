use std::path::Path;

fn main_window() -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
    let text = std::fs::read_to_string(path).expect("read tauri.conf.json");
    let json: serde_json::Value = serde_json::from_str(&text).expect("valid json");
    json["app"]["windows"]
        .as_array()
        .expect("windows array")
        .iter()
        .find(|w| w["label"].as_str() == Some("main"))
        .cloned()
        .expect("a window labelled main")
}

fn size(window: &serde_json::Value, key: &str) -> u64 {
    window[key]
        .as_u64()
        .unwrap_or_else(|| panic!("main window has no numeric {key}: {window}"))
}

#[test]
fn main_window_has_a_minimum_size() {
    let window = main_window();
    assert_eq!(size(&window, "minWidth"), 720);
    assert_eq!(size(&window, "minHeight"), 480);
    assert!(
        size(&window, "width") >= 720,
        "width below minWidth: {window}"
    );
    assert!(
        size(&window, "height") >= 480,
        "height below minHeight: {window}"
    );
}
