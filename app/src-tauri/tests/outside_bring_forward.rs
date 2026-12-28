use std::path::Path;

fn lib() -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs")).unwrap()
}

fn body<'a>(text: &'a str, start: &str) -> &'a str {
    let at = text
        .find(start)
        .unwrap_or_else(|| panic!("lib.rs has {start}"));
    let rest = &text[at..];
    let end = rest.find("\n}\n").map_or(rest.len(), |e| e + 3);
    &rest[..end]
}

// A file sent to a running Peroun opens where the owner can see it, from the open event as from
// a second launch.
#[test]
fn files_from_outside_bring_the_window_forward() {
    let lib = lib();
    let helper = body(&lib, "fn bring_forward(");
    for call in [".unminimize()", ".show()", ".set_focus()"] {
        assert!(helper.contains(call), "bring_forward calls {call}");
    }
    let single = body(&lib, "tauri_plugin_single_instance::init(");
    let single = &single[..single.find("}))").expect("the callback ends")];
    assert!(single.contains("bring_forward(app)"), "a second launch");
    let opened = &lib[lib.find("RunEvent::Opened").expect("the open event")..];
    let arm = &opened[..opened.find("RunEvent::Exit").unwrap_or(opened.len())];
    assert!(arm.contains("bring_forward(app)"), "the open event");
}
