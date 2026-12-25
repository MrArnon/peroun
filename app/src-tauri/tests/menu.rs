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
}
