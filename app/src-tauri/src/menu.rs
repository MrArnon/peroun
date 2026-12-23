use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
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

const ACTIONS: [(&str, &str, &str, Section); 9] = [
    ("newSession", "New Session", "CmdOrCtrl+N", Section::File),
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

fn items<R: Runtime>(app: &AppHandle<R>, section: Section) -> tauri::Result<Vec<MenuItem<R>>> {
    native_items(section)
        .into_iter()
        .map(|s| MenuItem::with_id(app, s.id, s.label, true, s.accelerator))
        .collect()
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let file = Submenu::with_id(app, "file", "File", true)?;
    for item in items(app, Section::File)? {
        file.append(&item)?;
    }
    platform::finish_file(app, &file)?;

    let edit = Submenu::with_id(app, "edit", "Edit", true)?;
    platform::undo_redo(app, &edit)?;
    edit.append_items(&[
        &PredefinedMenuItem::cut(app, None)?,
        &PredefinedMenuItem::copy(app, None)?,
        &PredefinedMenuItem::paste(app, None)?,
        &PredefinedMenuItem::select_all(app, None)?,
    ])?;

    let view = Submenu::with_id(app, "view", "View", true)?;
    for item in items(app, Section::View)? {
        view.append(&item)?;
    }
    view.append(&PredefinedMenuItem::separator(app)?)?;
    for item in items(app, Section::Panes)? {
        view.append(&item)?;
    }

    let menu = Menu::new(app)?;
    if let Some(app_menu) = platform::app_menu(app)? {
        menu.append(&app_menu)?;
    }
    menu.append_items(&[&file, &edit, &view])?;
    if let Some(window) = platform::window_menu(app)? {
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
    use tauri::menu::{PredefinedMenuItem, Submenu};
    use tauri::{AppHandle, Runtime};

    // ⌘ shortcuts never collide with terminal control keys.
    pub(super) const NATIVE_ACCELERATORS: bool = true;

    // The predefined quit item quits without a menu event.
    pub(super) const QUIT_ID: Option<&str> = None;

    pub(super) fn label_with_hint(label: &str, _hint: &str) -> String {
        label.to_owned()
    }

    pub(super) fn app_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Option<Submenu<R>>> {
        let name = app.package_info().name.clone();
        let menu = Submenu::with_id(app, "app", name, true)?;
        menu.append_items(&[
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ])?;
        Ok(Some(menu))
    }

    pub(super) fn finish_file<R: Runtime>(
        _app: &AppHandle<R>,
        _file: &Submenu<R>,
    ) -> tauri::Result<()> {
        Ok(())
    }

    pub(super) fn undo_redo<R: Runtime>(
        app: &AppHandle<R>,
        edit: &Submenu<R>,
    ) -> tauri::Result<()> {
        edit.append_items(&[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
        ])
    }

    pub(super) fn window_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Option<Submenu<R>>> {
        let menu = Submenu::with_id(app, "window", "Window", true)?;
        menu.append_items(&[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
        ])?;
        Ok(Some(menu))
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use tauri::menu::{MenuItem, PredefinedMenuItem, Submenu};
    use tauri::{AppHandle, Runtime};

    // The window's accelerators run before the webview, so they would take Ctrl keys from
    // the terminal; the webview's keydown handles shortcuts here and the menu only shows them.
    pub(super) const NATIVE_ACCELERATORS: bool = false;

    pub(super) const QUIT_ID: Option<&str> = Some("quit");

    // Text after a tab sits in the shortcut column of a Win32 menu.
    #[cfg(windows)]
    pub(super) fn label_with_hint(label: &str, hint: &str) -> String {
        format!("{label}\t{hint}")
    }

    #[cfg(not(windows))]
    pub(super) fn label_with_hint(label: &str, hint: &str) -> String {
        format!("{label} ({hint})")
    }

    pub(super) fn app_menu<R: Runtime>(_app: &AppHandle<R>) -> tauri::Result<Option<Submenu<R>>> {
        Ok(None)
    }

    // The predefined quit item is missing on Linux, so a plain item quits everywhere here.
    pub(super) fn finish_file<R: Runtime>(
        app: &AppHandle<R>,
        file: &Submenu<R>,
    ) -> tauri::Result<()> {
        file.append_items(&[
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
        ])
    }

    // The webviews handle Ctrl+Z and Ctrl+Y themselves; registered here they would leave
    // the terminal.
    pub(super) fn undo_redo<R: Runtime>(
        _app: &AppHandle<R>,
        _edit: &Submenu<R>,
    ) -> tauri::Result<()> {
        Ok(())
    }

    pub(super) fn window_menu<R: Runtime>(
        _app: &AppHandle<R>,
    ) -> tauri::Result<Option<Submenu<R>>> {
        Ok(None)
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
}
