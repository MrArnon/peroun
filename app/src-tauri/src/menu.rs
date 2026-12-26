use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Runtime};

/// One app action as the native menu shows it; `id` is the action name the UI handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuSpec {
    pub id: String,
    pub label: String,
    pub accelerator: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    File,
    View,
    Panes,
}

const ACTIONS: [(&str, &str, &str, Section); 15] = [
    ("newSession", "New Session", "CmdOrCtrl+N", Section::File),
    ("newTerminal", "New Terminal", "Ctrl+`", Section::File),
    ("openFile", "Open File…", "CmdOrCtrl+O", Section::File),
    (
        "reopenTab",
        "Reopen Closed Tab",
        "CmdOrCtrl+Shift+T",
        Section::File,
    ),
    ("closeTab", "Close Tab", "CmdOrCtrl+W", Section::File),
    (
        "focusSearch",
        "Search Sessions",
        "CmdOrCtrl+K",
        Section::View,
    ),
    (
        "toggleSidebar",
        "Toggle Sidebar",
        "CmdOrCtrl+B",
        Section::View,
    ),
    (
        "focusMessage",
        "Focus Message Box",
        "CmdOrCtrl+L",
        Section::View,
    ),
    ("nextSession", "Next Session", "Ctrl+Tab", Section::View),
    (
        "previousSession",
        "Previous Session",
        "Ctrl+Shift+Tab",
        Section::View,
    ),
    ("split", "Split Pane", "CmdOrCtrl+\\", Section::Panes),
    ("focusPane1", "Focus Pane 1", "CmdOrCtrl+1", Section::Panes),
    ("focusPane2", "Focus Pane 2", "CmdOrCtrl+2", Section::Panes),
    ("focusPane3", "Focus Pane 3", "CmdOrCtrl+3", Section::Panes),
    ("focusPane4", "Focus Pane 4", "CmdOrCtrl+4", Section::Panes),
];

const MENU_ACTION_EVENT: &str = "menu-action";

pub fn menu_items() -> Vec<MenuSpec> {
    ACTIONS
        .iter()
        .map(|(id, label, accelerator, _)| MenuSpec {
            id: (*id).to_owned(),
            label: (*label).to_owned(),
            accelerator: Some((*accelerator).to_owned()),
        })
        .collect()
}

/// The items of one section as this platform's native menu registers them.
fn native_items(section: Section) -> Vec<MenuSpec> {
    ACTIONS
        .iter()
        .filter(|a| a.3 == section)
        .map(|(id, label, accelerator, _)| {
            if platform::NATIVE_ACCELERATORS {
                MenuSpec {
                    id: (*id).to_owned(),
                    label: (*label).to_owned(),
                    accelerator: Some((*accelerator).to_owned()),
                }
            } else {
                MenuSpec {
                    id: (*id).to_owned(),
                    label: platform::label_with_hint(
                        label,
                        &accelerator.replace("CmdOrCtrl", "Ctrl"),
                    ),
                    accelerator: None,
                }
            }
        })
        .collect()
}

fn append_items<R: Runtime>(
    app: &AppHandle<R>,
    menu: &Submenu<R>,
    section: Section,
) -> tauri::Result<()> {
    for s in native_items(section) {
        let item = MenuItem::with_id(app, s.id, s.label, true, s.accelerator)?;
        // A key the menu library refuses only leaves the menu; the webview's keydown still runs it.
        if menu.append(&item).is_err() {
            item.set_accelerator(None::<&str>)?;
            menu.append(&item)?;
        }
    }
    Ok(())
}

/// An item the OS provides, so this platform's menus can be listed without an app handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum Native {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    Maximize,
    Separator,
}

fn native<R: Runtime>(app: &AppHandle<R>, item: Native) -> tauri::Result<PredefinedMenuItem<R>> {
    match item {
        Native::About => {
            let info = app.package_info();
            let metadata = AboutMetadata {
                name: Some(info.name.clone()),
                version: Some(info.version.to_string()),
                ..Default::default()
            };
            PredefinedMenuItem::about(app, None, Some(metadata))
        }
        Native::Services => PredefinedMenuItem::services(app, None),
        Native::Hide => PredefinedMenuItem::hide(app, None),
        Native::HideOthers => PredefinedMenuItem::hide_others(app, None),
        Native::ShowAll => PredefinedMenuItem::show_all(app, None),
        Native::Quit => PredefinedMenuItem::quit(app, None),
        Native::Undo => PredefinedMenuItem::undo(app, None),
        Native::Redo => PredefinedMenuItem::redo(app, None),
        Native::Cut => PredefinedMenuItem::cut(app, None),
        Native::Copy => PredefinedMenuItem::copy(app, None),
        Native::Paste => PredefinedMenuItem::paste(app, None),
        Native::SelectAll => PredefinedMenuItem::select_all(app, None),
        Native::Minimize => PredefinedMenuItem::minimize(app, None),
        Native::Maximize => PredefinedMenuItem::maximize(app, None),
        Native::Separator => PredefinedMenuItem::separator(app),
    }
}

fn native_submenu<R: Runtime>(
    app: &AppHandle<R>,
    id: &str,
    title: &str,
    list: &[Native],
) -> tauri::Result<Option<Submenu<R>>> {
    if list.is_empty() {
        return Ok(None);
    }
    let menu = Submenu::with_id(app, id, title, true)?;
    for item in list {
        menu.append(&native(app, *item)?)?;
    }
    Ok(Some(menu))
}

// `&` marks the Alt key letter on Windows and Linux; muda drops it on macOS.
const FILE_TITLE: &str = "&File";
const EDIT_TITLE: &str = "&Edit";
const VIEW_TITLE: &str = "&View";
const WINDOW_TITLE: &str = "&Window";

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let file = Submenu::with_id(app, "file", FILE_TITLE, true)?;
    append_items(app, &file, Section::File)?;
    platform::finish_file(app, &file)?;

    let view = Submenu::with_id(app, "view", VIEW_TITLE, true)?;
    append_items(app, &view, Section::View)?;
    view.append(&PredefinedMenuItem::separator(app)?)?;
    append_items(app, &view, Section::Panes)?;

    let menu = Menu::new(app)?;
    let name = app.package_info().name.clone();
    if let Some(app_menu) = native_submenu(app, "app", &name, platform::APP_MENU)? {
        menu.append(&app_menu)?;
    }
    menu.append(&file)?;
    if let Some(edit) = native_submenu(app, "edit", EDIT_TITLE, platform::EDIT_MENU)? {
        menu.append(&edit)?;
    }
    menu.append(&view)?;
    if let Some(window) = native_submenu(app, "window", WINDOW_TITLE, platform::WINDOW_MENU)? {
        menu.append(&window)?;
    }
    Ok(menu)
}

pub fn on_event<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if platform::QUIT_ID == Some(id) {
        app.exit(0);
    } else if ACTIONS.iter().any(|a| a.0 == id) {
        let _ = app.emit(MENU_ACTION_EVENT, id);
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::Native::{self, *};
    use tauri::menu::Submenu;
    use tauri::{AppHandle, Runtime};

    // ⌘ shortcuts never collide with terminal control keys, and a shell has no use for ⌃Tab
    // or ⌃`.
    pub(super) const NATIVE_ACCELERATORS: bool = true;

    // The predefined quit item quits without a menu event.
    pub(super) const QUIT_ID: Option<&str> = None;

    // No Close Window: its ⌘W belongs to Close Tab.
    pub(super) const APP_MENU: &[Native] = &[
        About, Separator, Services, Separator, Hide, HideOthers, ShowAll, Separator, Quit,
    ];

    pub(super) const EDIT_MENU: &[Native] = &[Undo, Redo, Separator, Cut, Copy, Paste, SelectAll];

    pub(super) const WINDOW_MENU: &[Native] = &[Minimize, Maximize];

    pub(super) fn label_with_hint(label: &str, _hint: &str) -> String {
        label.to_owned()
    }

    pub(super) fn finish_file<R: Runtime>(
        _app: &AppHandle<R>,
        _file: &Submenu<R>,
    ) -> tauri::Result<()> {
        Ok(())
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::Native;
    use tauri::menu::{MenuItem, PredefinedMenuItem, Submenu};
    use tauri::{AppHandle, Runtime};

    // The window's accelerators run before the webview, so they would take Ctrl keys from
    // the terminal; the webview's keydown handles shortcuts here and the menu only shows them.
    pub(super) const NATIVE_ACCELERATORS: bool = false;

    pub(super) const QUIT_ID: Option<&str> = Some("quit");

    pub(super) const APP_MENU: &[Native] = &[];

    // Win32 registers the clipboard items' Ctrl+X/C/V/A ahead of the webview, which would take
    // Ctrl+C from the terminal; the webviews handle those keys themselves.
    #[cfg(windows)]
    pub(super) const EDIT_MENU: &[Native] = &[];

    // GTK only labels these items with their keys and leaves the keys to the webview. Undo and
    // Redo would register theirs, so they are left out.
    #[cfg(not(windows))]
    pub(super) const EDIT_MENU: &[Native] =
        &[Native::Cut, Native::Copy, Native::Paste, Native::SelectAll];

    pub(super) const WINDOW_MENU: &[Native] = &[];

    // Text after a tab sits in the shortcut column of a Win32 menu.
    #[cfg(windows)]
    pub(super) fn label_with_hint(label: &str, hint: &str) -> String {
        format!("{label}\t{hint}")
    }

    #[cfg(not(windows))]
    pub(super) fn label_with_hint(label: &str, hint: &str) -> String {
        format!("{label} ({hint})")
    }

    // The predefined quit item is missing on Linux, so a plain item quits everywhere here.
    pub(super) fn finish_file<R: Runtime>(
        app: &AppHandle<R>,
        file: &Submenu<R>,
    ) -> tauri::Result<()> {
        file.append_items(&[
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "&Quit", true, None::<&str>)?,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_native() -> Vec<MenuSpec> {
        [Section::File, Section::View, Section::Panes]
            .into_iter()
            .flat_map(native_items)
            .collect()
    }

    #[test]
    fn native_items_cover_every_action() {
        let ids: Vec<String> = all_native().into_iter().map(|s| s.id).collect();
        let spec: Vec<String> = menu_items().into_iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), spec.len());
        assert!(spec.iter().all(|id| ids.contains(id)));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_items_register_the_spec_accelerators() {
        let spec = menu_items();
        for item in all_native() {
            let want = spec
                .iter()
                .find(|s| s.id == item.id)
                .map(|s| &s.accelerator);
            assert_eq!(Some(&item.accelerator), want, "{}", item.id);
            assert!(!item.label.contains("Ctrl"), "{}", item.label);
        }
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn off_mac_items_register_no_accelerators_and_show_the_shortcut() {
        for item in all_native() {
            assert_eq!(item.accelerator, None, "{}", item.id);
            assert!(item.label.contains("Ctrl+"), "{}", item.label);
            assert!(!item.label.contains("CmdOrCtrl"), "{}", item.label);
        }
        let close = all_native()
            .into_iter()
            .find(|s| s.id == "closeTab")
            .map(|s| s.label);
        #[cfg(windows)]
        assert_eq!(close.as_deref(), Some("Close Tab\tCtrl+W"));
        #[cfg(not(windows))]
        assert_eq!(close.as_deref(), Some("Close Tab (Ctrl+W)"));
    }

    #[test]
    fn menu_titles_carry_distinct_mnemonics() {
        let titles = [FILE_TITLE, EDIT_TITLE, VIEW_TITLE, WINDOW_TITLE];
        let letters: Vec<char> = titles
            .iter()
            .map(|t| {
                assert_eq!(t.matches('&').count(), 1, "{t}");
                let letter = t.split('&').nth(1).and_then(|r| r.chars().next());
                letter.unwrap_or_else(|| panic!("{t}")).to_ascii_lowercase()
            })
            .collect();
        for (i, l) in letters.iter().enumerate() {
            assert!(!letters[i + 1..].contains(l), "{l}");
        }
        let plain: Vec<String> = titles.iter().map(|t| t.replace('&', "")).collect();
        assert_eq!(plain, ["File", "Edit", "View", "Window"]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_app_menu_has_about_and_services_but_no_close_window() {
        use Native::*;
        assert_eq!(platform::APP_MENU.first(), Some(&About));
        assert!(platform::APP_MENU.contains(&Services));
        assert_eq!(platform::APP_MENU.last(), Some(&Quit));
        assert_eq!(
            platform::EDIT_MENU,
            [Undo, Redo, Separator, Cut, Copy, Paste, SelectAll]
        );
        assert_eq!(platform::WINDOW_MENU, [Minimize, Maximize]);
    }

    #[cfg(windows)]
    #[test]
    fn windows_drops_the_edit_menu_so_ctrl_c_reaches_the_terminal() {
        assert!(platform::EDIT_MENU.is_empty());
        assert!(platform::APP_MENU.is_empty());
        assert!(platform::WINDOW_MENU.is_empty());
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    #[test]
    fn linux_keeps_label_only_clipboard_items() {
        use Native::*;
        assert_eq!(platform::EDIT_MENU, [Cut, Copy, Paste, SelectAll]);
        assert!(platform::APP_MENU.is_empty());
        assert!(platform::WINDOW_MENU.is_empty());
    }
}
