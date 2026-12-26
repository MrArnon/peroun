use std::collections::HashMap;

use peroun_lib::{MenuSpec, menu_items};

#[test]
fn menu_has_action_items_with_accelerators() {
    let items = menu_items();
    let by_id: HashMap<&str, &MenuSpec> = items.iter().map(|i| (i.id.as_str(), i)).collect();

    let expected = [
        ("newSession", "CmdOrCtrl+N"),
        ("focusSearch", "CmdOrCtrl+K"),
        ("split", "CmdOrCtrl+\\"),
        ("closeTab", "CmdOrCtrl+W"),
        ("focusPane1", "CmdOrCtrl+1"),
        ("focusPane2", "CmdOrCtrl+2"),
        ("focusPane3", "CmdOrCtrl+3"),
        ("focusPane4", "CmdOrCtrl+4"),
        ("toggleSidebar", "CmdOrCtrl+B"),
        ("newTerminal", "Ctrl+`"),
        ("reopenTab", "CmdOrCtrl+Shift+T"),
        ("focusMessage", "CmdOrCtrl+L"),
        ("nextSession", "Ctrl+Tab"),
        ("previousSession", "Ctrl+Shift+Tab"),
        ("openFile", "CmdOrCtrl+O"),
    ];
    for (id, accelerator) in expected {
        let item = by_id.get(id).unwrap_or_else(|| panic!("missing item {id}"));
        assert_eq!(item.accelerator.as_deref(), Some(accelerator), "{id}");
        assert!(!item.label.is_empty(), "{id}");
    }
    assert_eq!(by_id["openFile"].label.replace('&', ""), "Open File…");
    for id in expected.map(|(id, _)| id) {
        assert_eq!(items.iter().filter(|i| i.id == id).count(), 1, "{id}");
    }
    editor_items_are_in_file_and_view(&items);
}

fn plain(label: &str) -> String {
    label.replace('&', "")
}

// Which menu an item sits in, read from its spec with its own id, label and accelerator removed.
fn menu_of(item: &MenuSpec) -> String {
    let mut rest = format!("{item:?}");
    for text in [
        format!("{:?}", item.id),
        format!("{:?}", item.label),
        format!("{:?}", item.accelerator),
    ] {
        rest = rest.replace(&text, "");
    }
    rest
}

fn editor_items_are_in_file_and_view(items: &[MenuSpec]) {
    let by_id: HashMap<&str, &MenuSpec> = items.iter().map(|i| (i.id.as_str(), i)).collect();

    let save_all = if cfg!(target_os = "macos") {
        Some("Alt+Cmd+S")
    } else {
        None
    };
    let expected = [
        ("save", "Save", Some("CmdOrCtrl+S"), "File"),
        ("saveAll", "Save All", save_all, "File"),
        ("quickOpen", "Quick Open…", Some("CmdOrCtrl+P"), "File"),
        ("showFiles", "Files", Some("CmdOrCtrl+Shift+E"), "View"),
        (
            "showSearch",
            "Search in Files",
            Some("CmdOrCtrl+Shift+F"),
            "View",
        ),
    ];
    for (id, label, accelerator, menu) in expected {
        let item = by_id.get(id).unwrap_or_else(|| panic!("missing item {id}"));
        assert_eq!(plain(&item.label), label, "{id}");
        assert_eq!(item.accelerator.as_deref(), accelerator, "{id}");
        let other = if menu == "File" { "View" } else { "File" };
        let place = menu_of(item);
        assert!(place.contains(menu), "{id} is not in {menu}: {item:?}");
        assert!(!place.contains(other), "{id} is in {other}: {item:?}");
        assert_eq!(items.iter().filter(|i| i.id == id).count(), 1, "{id}");
    }
}

#[test]
fn quit_is_a_plain_item_everywhere() {
    let items = menu_items();
    let quits: Vec<&MenuSpec> = items.iter().filter(|i| i.id == "quit").collect();
    assert_eq!(quits.len(), 1, "one plain quit item");
    let quit = quits[0];
    assert!(!plain(&quit.label).is_empty());
    if cfg!(target_os = "macos") {
        assert_eq!(plain(&quit.label), "Quit Peroun");
        assert_eq!(quit.accelerator.as_deref(), Some("CmdOrCtrl+Q"));
    }
    let others = items
        .iter()
        .filter(|i| i.id != "quit" && plain(&i.label).contains("Quit"))
        .count();
    assert_eq!(others, 0, "a second quit item");
}
