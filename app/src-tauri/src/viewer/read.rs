use std::io::Read;
use std::path::{Component, Path};

use tauri::{AppHandle, Manager};

use super::access::{Granted, ViewerState};
use super::kind::{
    HEAD_BYTES, TEXT_LIMIT, detect, language_hint, limit_for, media_type, open_regular, utf16_units,
};
use super::{FileStamp, RepoPath, TextContent, TextEncoding, ViewKind, ViewerFile};
use crate::{OpenAction, ResolvedPaths, check_known, entry_facts, known_folders, open_action};

pub const UNREADABLE: &str = "The file could not be read";
pub const TOO_LARGE: &str = "Too large to show here";

/// What the UI is told about a file it may now read by `id`.
pub fn file_facts(
    id: String,
    granted: &Granted,
    known: &[std::path::PathBuf],
) -> Result<ViewerFile, String> {
    let path = &granted.path;
    let meta = std::fs::metadata(path).map_err(|_| UNREADABLE)?;
    let head = read_head(path)?;
    let kind = detect(path, &head);
    let relative = relative_path(path, &granted.root);
    let repo = in_repo(&granted.root, known).then(|| RepoPath {
        cwd: display_path(&granted.root),
        path: relative.clone().unwrap_or_default(),
    });
    Ok(ViewerFile {
        id,
        path: display_path(path),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        bytes: meta.len(),
        modified_ms: modified_ms(&meta),
        media_type: media_type(kind.clone(), &head).map(str::to_string),
        language: language_hint(path),
        too_large: limit_for(kind.clone()).is_some_and(|limit| meta.len() > limit),
        kind,
        repo,
        relative,
        quick_look: cfg!(target_os = "macos"),
    })
}

/// A canonical path as the system writes it, without the Windows verbatim prefix.
pub fn display_path(canonical: &Path) -> String {
    plain_path(canonical.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

/// [`display_path`] as a path: links, tabs and the core's own lookups share this one form.
pub fn plain_path(canonical: std::path::PathBuf) -> std::path::PathBuf {
    #[cfg(windows)]
    if let Some(text) = canonical.to_str() {
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{rest}").into();
        }
        if let Some(rest) = text.strip_prefix(r"\\?\")
            && rest.as_bytes().get(1) == Some(&b':')
        {
            return rest.into();
        }
    }
    canonical
}

pub fn decode_text(bytes: &[u8]) -> TextContent {
    let utf16 = |rest: &[u8], read: fn([u8; 2]) -> u16| {
        let mut text = String::from_utf16_lossy(&utf16_units(rest, read));
        if rest.len() % 2 == 1 {
            text.push(char::REPLACEMENT_CHARACTER);
        }
        text
    };
    let (text, encoding) = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        match std::str::from_utf8(rest) {
            Ok(text) => (text.to_string(), TextEncoding::Utf8Bom),
            Err(_) => (
                String::from_utf8_lossy(rest).into_owned(),
                TextEncoding::Lossy,
            ),
        }
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        (utf16(rest, u16::from_le_bytes), TextEncoding::Utf16Le)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        (utf16(rest, u16::from_be_bytes), TextEncoding::Utf16Be)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(text) => (text.to_string(), TextEncoding::Utf8),
            Err(_) => (
                String::from_utf8_lossy(bytes).into_owned(),
                TextEncoding::Lossy,
            ),
        }
    };
    let crlf = text.contains("\r\n");
    let text = if crlf {
        text.replace("\r\n", "\n")
    } else {
        text
    };
    TextContent {
        text,
        encoding,
        crlf,
    }
}

pub fn read_text(granted: &Granted) -> Result<TextContent, String> {
    read_raw(granted).map(|(_, bytes)| decode_text(&bytes))
}

/// The file's bytes, at most its kind's limit. An archive is bounded here, because the webview
/// unpacks a document's bytes itself.
pub fn read_bytes(granted: &Granted) -> Result<Vec<u8>, String> {
    use peroun_docs::DeckError;
    let (kind, bytes) = read_raw(granted)?;
    let checked = match kind {
        ViewKind::Image | ViewKind::Pdf => Ok(()),
        ViewKind::Docx => peroun_docs::check_package(&bytes),
        _ => match peroun_docs::check_package(&bytes) {
            Err(DeckError::Unreadable) => Ok(()),
            other => other,
        },
    };
    match checked {
        Ok(()) => Ok(bytes),
        Err(DeckError::TooLarge) => Err(TOO_LARGE.into()),
        Err(DeckError::Unreadable) => Err(UNREADABLE.into()),
    }
}

// One handle serves the head and the body, so the file is never opened by path twice.
fn read_raw(granted: &Granted) -> Result<(ViewKind, Vec<u8>), String> {
    let mut file = open_regular(&granted.path).map_err(|_| UNREADABLE)?;
    let len = file.metadata().map_err(|_| UNREADABLE)?.len();
    let mut bytes = Vec::with_capacity(HEAD_BYTES);
    (&mut file)
        .take(HEAD_BYTES as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| UNREADABLE)?;
    let kind = detect(&granted.path, &bytes);
    let limit = limit_for(kind.clone()).unwrap_or(TEXT_LIMIT);
    if len > limit {
        return Err(TOO_LARGE.into());
    }
    bytes.reserve(usize::try_from(len.min(limit)).unwrap_or(0));
    file.take(limit + 1 - bytes.len() as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| UNREADABLE)?;
    if bytes.len() as u64 > limit {
        return Err(TOO_LARGE.into());
    }
    Ok((kind, bytes))
}

pub fn stamp(granted: &Granted) -> Option<FileStamp> {
    let meta = std::fs::metadata(&granted.path).ok()?;
    meta.is_file().then(|| FileStamp {
        bytes: meta.len(),
        modified_ms: modified_ms(&meta),
    })
}

/// The link rule: documents open with their default app; anything else is shown in its folder.
pub fn default_action(path: &Path) -> OpenAction {
    match std::fs::metadata(path) {
        Ok(meta) => open_action(path, entry_facts(path, &meta)),
        Err(_) => OpenAction::Reveal,
    }
}

fn read_head(path: &Path) -> Result<Vec<u8>, String> {
    let file = open_regular(path).map_err(|_| UNREADABLE)?;
    let mut head = Vec::with_capacity(HEAD_BYTES);
    file.take(HEAD_BYTES as u64)
        .read_to_end(&mut head)
        .map_err(|_| UNREADABLE)?;
    Ok(head)
}

fn relative_path(path: &Path, root: &Path) -> Option<String> {
    let rest = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = rest
        .components()
        .filter_map(|c| match c {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn in_repo(root: &Path, known: &[std::path::PathBuf]) -> bool {
    check_known(&root.to_string_lossy(), known).is_ok()
        && root.ancestors().any(|dir| dir.join(".git").exists())
}

fn modified_ms(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

async fn blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle, &ViewerState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<ViewerState>() {
        Some(state) => f(&app, &state),
        None => Err(UNREADABLE.to_string()),
    })
    .await
    .map_err(|_| UNREADABLE.to_string())?
}

fn facts_for(
    state: &ViewerState,
    (id, granted): (String, Granted),
    known: &[std::path::PathBuf],
) -> Result<ViewerFile, String> {
    file_facts(id.clone(), &granted, known).inspect_err(|_| state.close(&id))
}

#[tauri::command]
pub async fn viewer_open(app: AppHandle, path: String) -> Result<ViewerFile, String> {
    blocking(app, move |app, state| {
        let known = known_folders(app);
        let links = app.try_state::<ResolvedPaths>();
        let empty = ResolvedPaths::new(1);
        let links = links.as_deref().unwrap_or(&empty);
        let admitted = state.admit(&path, links, &known)?;
        facts_for(state, admitted, &known)
    })
    .await
}

#[tauri::command]
pub async fn viewer_pick(app: AppHandle) -> Result<Option<ViewerFile>, String> {
    blocking(app, |app, state| {
        let Some(path) = pick_file(app) else {
            return Ok(None);
        };
        let admitted = state.admit_picked(&path)?;
        facts_for(state, admitted, &known_folders(app)).map(Some)
    })
    .await
}

fn pick_file(app: &AppHandle) -> Option<std::path::PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app.dialog().file().set_title("Open File");
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.blocking_pick_file()?.into_path().ok()
}

#[tauri::command]
pub async fn viewer_open_relative(
    app: AppHandle,
    id: String,
    rel: String,
) -> Result<ViewerFile, String> {
    blocking(app, move |app, state| {
        let admitted = state.admit_relative(&id, &rel)?;
        facts_for(state, admitted, &known_folders(app))
    })
    .await
}

#[tauri::command]
pub async fn viewer_text(app: AppHandle, id: String) -> Result<TextContent, String> {
    blocking(app, move |_, state| read_text(&state.granted_in(&id)?)).await
}

#[tauri::command]
pub async fn viewer_bytes(app: AppHandle, id: String) -> Result<tauri::ipc::Response, String> {
    blocking(app, move |_, state| {
        read_bytes(&state.granted_in(&id)?).map(tauri::ipc::Response::new)
    })
    .await
}

#[tauri::command]
pub async fn viewer_stat(app: AppHandle, id: String) -> Result<Option<FileStamp>, String> {
    blocking(app, move |_, state| {
        Ok(state.granted_in(&id).ok().as_ref().and_then(stamp))
    })
    .await
}

#[tauri::command]
pub fn viewer_close(app: AppHandle, id: String) -> Result<(), String> {
    if let Some(state) = app.try_state::<ViewerState>() {
        state.close(&id);
    }
    Ok(())
}

#[tauri::command]
pub async fn viewer_open_default(app: AppHandle, id: String) -> Result<(), String> {
    blocking(app, move |_, state| {
        let granted = state.granted_in(&id)?;
        let shown = display_path(&granted.path);
        match default_action(&granted.path) {
            OpenAction::Open => tauri_plugin_opener::open_path(&shown, None::<&str>)
                .map_err(|_| UNREADABLE.to_string()),
            OpenAction::Reveal => reveal(&shown),
        }
    })
    .await
}

#[tauri::command]
pub async fn viewer_reveal(app: AppHandle, id: String) -> Result<(), String> {
    blocking(app, move |_, state| {
        reveal(&display_path(&state.granted_in(&id)?.path))
    })
    .await
}

fn reveal(path: &str) -> Result<(), String> {
    tauri_plugin_opener::reveal_item_in_dir(path).map_err(|_| UNREADABLE.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invalid_body_after_a_utf8_bom_is_lossy() {
        let out = decode_text(&[0xEF, 0xBB, 0xBF, b'a', 0x93, b'b']);
        assert_eq!(out.encoding, TextEncoding::Lossy);
        assert_eq!(out.text, "a\u{FFFD}b");
    }

    #[test]
    fn a_valid_body_after_a_utf8_bom_keeps_its_label() {
        let out = decode_text(&[0xEF, 0xBB, 0xBF, b'a']);
        assert_eq!(out.encoding, TextEncoding::Utf8Bom);
        assert_eq!(out.text, "a");
    }

    #[test]
    fn an_odd_trailing_utf16_byte_shows_as_a_replacement() {
        let out = decode_text(&[0xFF, 0xFE, b'a', 0, b'b']);
        assert_eq!(out.encoding, TextEncoding::Utf16Le);
        assert_eq!(out.text, "a\u{FFFD}");
        let out = decode_text(&[0xFE, 0xFF, 0, b'a', b'b']);
        assert_eq!(out.text, "a\u{FFFD}");
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_in_place_of_the_file_does_not_block_a_read() {
        let dir = tempfile::tempdir().unwrap();
        let fifo = dir.path().join("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());
        let granted = Granted {
            path: fifo,
            root: dir.path().to_path_buf(),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send((read_bytes(&granted), read_text(&granted)));
        });
        let (bytes, text) = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("a read of a FIFO returned");
        assert_eq!(bytes, Err(UNREADABLE.to_string()));
        assert_eq!(text.map(|t| t.text), Err(UNREADABLE.to_string()));
    }
}
