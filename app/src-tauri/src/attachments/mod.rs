mod sniff;
mod store;
pub mod tree;

use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::agent::{AgentHost, AgentState, LiveSession, PromptInput};

pub use sniff::{ImageInfo, sniff_image};
pub use store::{AttachmentStore, DropLog, Held};

pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_IMAGE_SIDE: u32 = 8000;
pub const MAX_PER_MESSAGE: usize = 10;
pub const MAX_PENDING: usize = 40;
pub const MAX_PENDING_IMAGE_BYTES: usize = 40 * 1024 * 1024;
// Encoded, this keeps a prompt line under the sidecar protocol's 16 MiB limit.
pub const MAX_MESSAGE_IMAGE_BYTES: usize = 11 * 1024 * 1024;
pub const MAX_HELD_IMAGE_BYTES: usize = 160 * 1024 * 1024;
pub const DROP_TTL: Duration = Duration::from_secs(60);

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub kind: AttachmentKind,
    pub name: String,
    pub path: Option<String>,
    pub media_type: Option<String>,
    pub bytes: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub preview_data_url: Option<String>,
}

// Image data stays out of logs and panics: the preview shows only its length.
impl fmt::Debug for Attachment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attachment")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("name", &self.name)
            .field("path", &self.path)
            .field("media_type", &self.media_type)
            .field("bytes", &self.bytes)
            .field("width", &self.width)
            .field("height", &self.height)
            .field(
                "preview_len",
                &self.preview_data_url.as_ref().map(String::len),
            )
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AttachmentKind {
    Image,
    File,
    Folder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachError {
    TooLarge,
    TooBig,
    NotImage,
    TooMany,
    MessageTooLarge,
    SessionFull,
    BadName,
    NotDropped,
    NotFound,
    Unknown,
    InvalidId,
    UsedId,
    Empty,
    NoSession,
}

impl AttachError {
    #[must_use]
    pub fn message(self) -> &'static str {
        match self {
            AttachError::TooLarge => "Images up to 5 MB.",
            AttachError::TooBig => "Images up to 8000 pixels a side.",
            AttachError::NotImage => "PNG, JPEG, GIF or WebP only.",
            AttachError::TooMany => "Up to 10 attachments a message.",
            AttachError::MessageTooLarge => "Images up to 11 MB a message.",
            AttachError::SessionFull => "Too many attachments are waiting in this session.",
            AttachError::BadName => "This file name cannot be attached.",
            AttachError::NotDropped => "Drop the files again.",
            AttachError::NotFound => "The file is no longer there.",
            AttachError::Unknown => "An attachment is no longer available.",
            AttachError::InvalidId => "The message id is not valid.",
            AttachError::UsedId => "The message id was used already.",
            AttachError::Empty => "Nothing to send.",
            AttachError::NoSession => "The session is not open.",
        }
    }
}

impl From<AttachError> for String {
    fn from(e: AttachError) -> String {
        e.message().to_string()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum Taken {
    Image {
        name: String,
        media_type: &'static str,
        data: Vec<u8>,
    },
    Path {
        kind: AttachmentKind,
        path: PathBuf,
    },
}

impl fmt::Debug for Taken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Taken::Image {
                name,
                media_type,
                data,
            } => f
                .debug_struct("Image")
                .field("name", name)
                .field("media_type", media_type)
                .field("data_len", &data.len())
                .finish(),
            Taken::Path { kind, path } => f
                .debug_struct("Path")
                .field("kind", kind)
                .field("path", path)
                .finish(),
        }
    }
}

/// The `@` mention the agent expands: relative with `/` inside `cwd`, else absolute. Paths reach
/// it through `AttachmentStore::add_path`, which refuses quotes and names that are not UTF-8.
#[must_use]
pub fn mention(cwd: &Path, kind: AttachmentKind, path: &Path) -> String {
    let inside = path
        .strip_prefix(cwd)
        .ok()
        .map(Path::to_path_buf)
        .or_else(|| {
            let real = plain(std::fs::canonicalize(cwd).ok()?);
            path.strip_prefix(real).ok().map(Path::to_path_buf)
        });
    let mut text = match inside {
        Some(rel) if rel.components().all(|c| matches!(c, Component::Normal(_))) => {
            let parts: Vec<String> = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            match parts.first() {
                None => ".".to_string(),
                // Such a start would read as the home folder, a mention or an option.
                Some(first) if first.starts_with(['~', '@', '-']) => {
                    format!("./{}", parts.join("/"))
                }
                Some(_) => parts.join("/"),
            }
        }
        _ => path.display().to_string(),
    };
    if kind == AttachmentKind::Folder && !text.ends_with(['/', '\\']) {
        text.push('/');
    }
    if text.chars().any(char::is_whitespace) {
        format!("@\"{text}\"")
    } else {
        format!("@{text}")
    }
}

/// Sends a prompt with the session's pending attachments; on any failure they stay pending.
pub fn send_prompt(
    host: &AgentHost,
    store: &AttachmentStore,
    key: &str,
    text: String,
    uuid: Option<String>,
    ids: &[String],
) -> Result<(), String> {
    if uuid.as_deref().is_some_and(|id| !is_message_id(id)) {
        return Err(AttachError::InvalidId.into());
    }
    if ids.len() > MAX_PER_MESSAGE {
        return Err(AttachError::TooMany.into());
    }
    if text.trim().is_empty() && ids.is_empty() {
        return Err(AttachError::Empty.into());
    }
    let cwd = host
        .list()
        .into_iter()
        .find(|l| l.key == key)
        .map(|l| PathBuf::from(l.cwd))
        .ok_or_else(|| format!("unknown session {key}"))?;
    if uuid.as_deref().is_some_and(|id| host.is_used_id(key, id)) {
        return Err(AttachError::UsedId.into());
    }
    if ids.is_empty() {
        return host.prompt_with(key, prompt_input(&cwd, text, uuid, Vec::new()));
    }
    let held = store.hold(key, ids)?;
    let result = host.prompt_with(key, prompt_input(&cwd, text, uuid, held.items()));
    if result.is_err() {
        store.put_back(key, held);
    }
    result
}

fn prompt_input(cwd: &Path, text: String, uuid: Option<String>, taken: Vec<Taken>) -> PromptInput {
    let mut mentions = Vec::new();
    let mut images = Vec::new();
    for item in taken {
        match item {
            Taken::Image {
                name,
                media_type,
                data,
            } => images.push((name, media_type, data)),
            Taken::Path { kind, path } => mentions.push(mention(cwd, kind, &path)),
        }
    }
    let text = match (text.trim().is_empty(), mentions.is_empty()) {
        (_, true) => text,
        (true, false) => mentions.join("\n"),
        (false, false) => format!("{text}\n\n{}", mentions.join("\n")),
    };
    PromptInput { text, uuid, images }
}

/// Attachments wait only for a session that is open, so stray keys cannot hold memory.
pub fn check_open(sessions: &[LiveSession], key: &str) -> Result<(), AttachError> {
    if sessions.iter().any(|s| s.key == key && s.state != "closed") {
        Ok(())
    } else {
        Err(AttachError::NoSession)
    }
}

fn open_session(app: &AppHandle, key: &str) -> Result<(), String> {
    let sessions = app
        .try_state::<AgentState>()
        .map(|s| s.list())
        .unwrap_or_default();
    if let Some(state) = app.try_state::<AttachmentState>() {
        state.store.drop_closed(&sessions);
    }
    Ok(check_open(&sessions, key)?)
}

/// A canonical lowercase version 4 UUID.
#[must_use]
pub fn is_message_id(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, &c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
        })
        && b[14] == b'4'
        && matches!(b[19], b'8' | b'9' | b'a' | b'b')
}

/// Drops Windows' verbatim prefix on drive and share paths, which the agent does not resolve.
pub(crate) fn plain(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = text.strip_prefix(r"\\?\")
            && rest.as_bytes().get(1) == Some(&b':')
        {
            return PathBuf::from(rest);
        }
    }
    path
}

#[derive(Default)]
pub struct AttachmentState {
    pub store: AttachmentStore,
    pub drops: DropLog,
}

impl fmt::Debug for AttachmentState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AttachmentState")
    }
}

fn state(app: &AppHandle) -> Result<tauri::State<'_, AttachmentState>, String> {
    app.try_state::<AttachmentState>()
        .ok_or_else(|| "Peroun is still starting".to_string())
}

#[tauri::command]
pub async fn attachment_add_image(
    app: AppHandle,
    key: String,
    media_type: String,
    data_base64: String,
    name: String,
) -> Result<Attachment, String> {
    let _ = media_type;
    open_session(&app, &key)?;
    if data_base64.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 + 4 {
        return Err(AttachError::TooLarge.into());
    }
    let bytes = STANDARD
        .decode(data_base64.as_bytes())
        .map_err(|_| AttachError::NotImage)?;
    Ok(state(&app)?.store.add_image(&key, bytes, &name)?)
}

#[tauri::command]
pub async fn attachment_add_paths(
    app: AppHandle,
    key: String,
    paths: Vec<String>,
) -> Result<Vec<Attachment>, String> {
    open_session(&app, &key)?;
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    state(&app)?.drops.claim(&paths, Instant::now())?;
    add_blocking(app, key, paths).await
}

// Reading files blocks, so it stays off the async runtime's worker threads.
async fn add_blocking(
    app: AppHandle,
    key: String,
    paths: Vec<PathBuf>,
) -> Result<Vec<Attachment>, String> {
    tauri::async_runtime::spawn_blocking(move || add_all(&state(&app)?.store, &key, &paths))
        .await
        .map_err(|e| e.to_string())?
}

// One refused path leaves nothing of the call pending.
fn add_all(
    store: &AttachmentStore,
    key: &str,
    paths: &[PathBuf],
) -> Result<Vec<Attachment>, String> {
    let mut added: Vec<Attachment> = Vec::with_capacity(paths.len());
    for path in paths {
        match store.add_path(key, path) {
            Ok(a) => added.push(a),
            Err(e) => {
                for a in &added {
                    store.remove(key, &a.id);
                }
                return Err(e.into());
            }
        }
    }
    Ok(added)
}

#[tauri::command]
pub async fn attachment_pick(app: AppHandle, key: String) -> Result<Vec<Attachment>, String> {
    open_session(&app, &key)?;
    let picker = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || pick_files(&picker))
        .await
        .map_err(|e| e.to_string())?;
    add_blocking(app, key, picked).await
}

fn pick_files(app: &AppHandle) -> Vec<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app.dialog().file().set_title("Attach files");
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .collect()
}

#[tauri::command]
pub fn attachment_remove(app: AppHandle, key: String, id: String) -> Result<(), String> {
    state(&app)?.store.remove(&key, &id);
    Ok(())
}

pub fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if window.label() != "main" {
        return;
    }
    if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event
        && let Some(state) = window.app_handle().try_state::<AttachmentState>()
    {
        state.drops.record(paths.clone(), Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::SidecarSpec;

    const KEY: &str = "k-1";

    fn idle_host() -> AgentHost {
        let spec = SidecarSpec {
            node: None,
            searched: Vec::new(),
            script: PathBuf::from("no-sidecar.mjs"),
            env: Vec::new(),
        };
        AgentHost::new(spec, |_, _| {})
    }

    #[test]
    fn a_batch_with_one_bad_path_adds_none_of_them() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.txt"), dir.path().join("b.txt"));
        std::fs::write(&a, "a").unwrap();
        std::fs::write(&b, "b").unwrap();
        let store = AttachmentStore::default();

        let missing = dir.path().join("gone.txt");
        let err = add_all(&store, KEY, &[a.clone(), b.clone(), missing]).unwrap_err();
        assert_eq!(err, AttachError::NotFound.message());
        let added = add_all(&store, KEY, std::slice::from_ref(&a)).unwrap();
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].name, "a.txt");
        // Only the last good batch is pending: the first batch was rolled back.
        let ids = vec![added[0].id.clone()];
        assert_eq!(store.take(KEY, &ids).unwrap().len(), 1);
        assert!(store.take(KEY, &ids).is_err());
    }

    #[test]
    fn a_prompt_is_refused_before_the_session_is_looked_up() {
        let (host, store) = (idle_host(), AttachmentStore::default());
        let send = |text: &str, uuid: Option<&str>, ids: &[String]| {
            send_prompt(&host, &store, KEY, text.into(), uuid.map(Into::into), ids)
        };
        assert_eq!(
            send("hi", Some("not-a-uuid"), &[]).unwrap_err(),
            "The message id is not valid."
        );
        let many: Vec<String> = (0..=MAX_PER_MESSAGE).map(|n| format!("a{n}")).collect();
        assert_eq!(
            send("hi", None, &many).unwrap_err(),
            "Up to 10 attachments a message."
        );
        assert_eq!(send(" \n", None, &[]).unwrap_err(), "Nothing to send.");
        assert_eq!(send("hi", None, &[]).unwrap_err(), "unknown session k-1");
    }

    fn path(kind: AttachmentKind, path: &Path) -> Taken {
        Taken::Path {
            kind,
            path: path.to_path_buf(),
        }
    }

    #[test]
    fn mentions_join_the_text_or_stand_alone() {
        let cwd = tempfile::tempdir().unwrap();
        let root = cwd.path();
        let file = path(AttachmentKind::File, &root.join("a.txt"));

        let alone = prompt_input(root, "  ".into(), None, vec![file.clone()]);
        assert_eq!(alone.text, "@a.txt");
        let joined = prompt_input(root, "look".into(), None, vec![file]);
        assert_eq!(joined.text, "look\n\n@a.txt");
        let plain = prompt_input(root, "just text".into(), None, Vec::new());
        assert_eq!(plain.text, "just text");

        let image = Taken::Image {
            name: "shot.png".into(),
            media_type: "image/png",
            data: vec![1, 2, 3],
        };
        let with_image = prompt_input(root, "see".into(), None, vec![image]);
        assert_eq!(with_image.text, "see");
        assert_eq!(
            with_image.images,
            vec![("shot.png".to_string(), "image/png", vec![1, 2, 3])]
        );
    }

    #[test]
    fn the_session_folder_itself_is_mentioned_as_dot() {
        let cwd = tempfile::tempdir().unwrap();
        assert_eq!(
            mention(cwd.path(), AttachmentKind::Folder, cwd.path()),
            "@./"
        );
        assert_eq!(mention(cwd.path(), AttachmentKind::File, cwd.path()), "@.");
    }

    #[test]
    fn debug_output_names_paths_but_not_image_bytes() {
        let shown = format!("{:?}", path(AttachmentKind::Folder, Path::new("/fake/dir")));
        assert!(shown.starts_with("Path {"), "{shown}");
        assert!(
            shown.contains("Folder") && shown.contains("/fake/dir"),
            "{shown}"
        );

        let image = Taken::Image {
            name: "shot.png".into(),
            media_type: "image/png",
            data: vec![7; 5],
        };
        let shown = format!("{image:?}");
        assert!(shown.contains("data_len: 5"), "{shown}");
        assert!(!shown.contains("[7"), "{shown}");
    }

    #[test]
    fn every_refusal_reads_as_a_sentence() {
        for (e, text) in [
            (AttachError::NotFound, "The file is no longer there."),
            (AttachError::InvalidId, "The message id is not valid."),
            (AttachError::Empty, "Nothing to send."),
        ] {
            assert_eq!(String::from(e), text);
        }
    }
}
