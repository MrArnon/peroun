---
id: P3-T23
title: "Attachments in the core"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T19]
test_commit: 356fa0d404c7dfef238ae7dd14f4de8eb6e2b7f4
feat_commit: bde3b421ca779d96e96f8e181c38b23d68b19b32
---

# P3-T23: Attachments in the core

Lane B, first. The core keeps a session's attachments until they are sent, accepts only files the
user picked, checks images by their bytes, and sends a prompt with image blocks, mentions and a
message id.

## Files

- Modify: `app/src-tauri/src/attachments.rs` (the stub; may become `attachments/mod.rs` with
  submodules), `app/src-tauri/src/agent/host.rs`, `app/src-tauri/src/ipc.rs`,
  `app/src-tauri/tests/fake-sidecar.mjs`
- Tests: `app/src-tauri/tests/attachments.rs`, `app/src-tauri/tests/agent_prompt_content.rs`
- Changelog: none (P3-T28 describes the feature)

## Shapes

From P3-S2 K1, K2 and K6 (`docs/spikes/s5-composer-probe.md`):

- The agent expands `@path` and `@"path with spaces"` (double quotes only) into the file's
  content, and `@folder/` into its listing, also one mention per line after a blank line, as
  step 3 writes them; relative, `./` and absolute paths resolve.
- The agent re-encodes and scales large images itself and keeps image data in its own transcript;
  the limits below are Peroun's own.
- The agent silently drops a message whose `uuid` it has already seen (no answer, no result), so a
  reused id must never reach it: hence `UsedId`.

## Behaviour

### Store

- `AttachmentStore` holds pending attachments per session key; ids are `a-<n>`, unique for the
  app run. Per session at most 40 attachments and 40 MiB of image bytes pending.
- **Images** are recognised by their first bytes only (PNG `89 50 4E 47 0D 0A 1A 0A`, JPEG
  `FF D8 FF`, GIF `GIF87a`/`GIF89a`, WebP `RIFF????WEBP`); width and height come from the header
  (PNG IHDR; GIF logical screen; JPEG the first SOF0–SOF15 marker except DHT, JPG and DAC; WebP
  `VP8` with its trailing space, `VP8L` or `VP8X`). An image whose header gives no size is not an image.
- `add_image` (a paste): bytes over 5 MiB → `TooLarge`; not an image → `NotImage`; a side over
  8000 → `TooBig`. The name is cleaned with `peroun_cli::text::clean_line(name, 120)`, "pasted
  image" when empty. The declared media type is ignored.
- `add_path` (a drop or a pick): the path must be absolute and exist; its file name must hold no
  control or bidi formatting character (`BadName`). A folder → a folder attachment. A file whose
  first 32 bytes sniff as an image, of at most 5 MiB and 8000 px a side → an image attachment (the
  whole file read); any other file, including an image over a limit → a file attachment (nothing
  read beyond those 32 bytes). The path is kept canonical.
- `remove` forgets one; `drop_session` forgets a session's attachments (called by `agent_close`).
- An image attachment's `previewDataUrl` is `data:<type>;base64,<data>`; files and folders have
  `null`.

### Drops and the dialog

- `on_window_event` records each native `DragDrop::Drop` of the main window in a `DropLog`: its
  paths and time. `attachment_add_paths` accepts a path only when it is in a drop recorded in the
  last 60 s that has not handed it out yet; it then marks it used. Any other path → `NotDropped`,
  and nothing in that call is added.
- `attachment_pick` opens the core's file dialog ("Attach files", several files) and adds what was
  picked; Cancel adds nothing and answers `[]`.

### Prompt

- `agent_prompt(key, text, uuid, attachments)`:
  1. `uuid`, when given, must be a canonical lowercase version 4 UUID not used before in this
     session (`InvalidId`, `UsedId`).
  2. At most 10 attachment ids, all pending for this session (`TooMany`, `Unknown`); checked
     before any is taken, so a refused prompt leaves the store as it was.
  3. The text sent is `text`, then for file and folder attachments a blank line and one
     `@<mention>` per line: the path relative to the session's folder with `/` when inside it,
     else absolute; a folder ends in `/`; a path with whitespace is written `@"<path>"`.
  4. Images go to the sidecar as `images: [{ mediaType, data }]` in attachment order, base64.
  5. History records `{ kind: "userPrompt", text: <text sent>, uuid?, images?: [{ name,
     mediaType, bytes }] }`: never image data.
  6. Taken attachments leave the store, whether or not the sidecar call succeeds.
- Empty text with no attachments is refused (`Empty`), as the composer already prevents.
- Every refusal is an `Err(String)` of the fixed message below; none holds a path or file text.

| Error | Message |
| --- | --- |
| `TooLarge` | Images up to 5 MB. |
| `TooBig` | Images up to 8000 pixels a side. |
| `NotImage` | PNG, JPEG, GIF or WebP only. |
| `TooMany` | Up to 10 attachments a message. |
| `SessionFull` | Too many attachments are waiting in this session. |
| `BadName` | This file name cannot be attached. |
| `NotDropped` | Drop the files again. |
| `NotFound` | The file is no longer there. |
| `Unknown` | An attachment is no longer available. |
| `InvalidId` | The message id is not valid. |
| `UsedId` | The message id was used already. |
| `Empty` | Nothing to send. |

## Interfaces

```rust
// app/src-tauri/src/attachments.rs, re-exported from the crate root
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_IMAGE_SIDE: u32 = 8000;
pub const MAX_PER_MESSAGE: usize = 10;
pub const MAX_PENDING: usize = 40;
pub const MAX_PENDING_IMAGE_BYTES: usize = 40 * 1024 * 1024;
pub const DROP_TTL: std::time::Duration = std::time::Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageInfo { pub media_type: &'static str, pub width: u32, pub height: u32 }
pub fn sniff_image(bytes: &[u8]) -> Option<ImageInfo>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachError { TooLarge, TooBig, NotImage, TooMany, SessionFull, BadName, NotDropped,
    NotFound, Unknown, InvalidId, UsedId, Empty }
impl AttachError { pub fn message(self) -> &'static str; }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taken {
    Image { name: String, media_type: &'static str, data: Vec<u8> },
    Path { kind: AttachmentKind, path: std::path::PathBuf },
}

#[derive(Default)]
pub struct AttachmentStore { /* Mutex inside */ }
impl AttachmentStore {
    pub fn add_image(&self, key: &str, bytes: Vec<u8>, name: &str) -> Result<Attachment, AttachError>;
    pub fn add_path(&self, key: &str, path: &std::path::Path) -> Result<Attachment, AttachError>;
    pub fn remove(&self, key: &str, id: &str);
    pub fn take(&self, key: &str, ids: &[String]) -> Result<Vec<Taken>, AttachError>;
    pub fn drop_session(&self, key: &str);
}

#[derive(Default)]
pub struct DropLog { /* Mutex inside */ }
impl DropLog {
    pub fn record(&self, paths: Vec<std::path::PathBuf>, at: std::time::Instant);
    /// All or nothing: every path must be unused in a drop younger than DROP_TTL at `now`.
    pub fn claim(&self, paths: &[std::path::PathBuf], now: std::time::Instant)
        -> Result<(), AttachError>;
}

pub fn mention(cwd: &std::path::Path, kind: AttachmentKind, path: &std::path::Path) -> String;
pub fn is_message_id(s: &str) -> bool;

#[derive(Default)]
pub struct AttachmentState { pub store: AttachmentStore, pub drops: DropLog }
```

```rust
// app/src-tauri/src/agent/host.rs
pub struct PromptInput { pub text: String, pub uuid: Option<String>,
    pub images: Vec<(String, &'static str, Vec<u8>)> }   // name, media type, bytes
impl AgentHost {
    /// Text-only prompts keep today's path; `prompt(key, text)` stays as a shorthand.
    pub fn prompt_with(&self, key: &str, input: PromptInput) -> Result<(), String>;
}
```

`agent_prompt` in `ipc.rs` checks the id and takes the attachments from `AttachmentState`, builds
the text with `mention`, and calls `prompt_with`. The sidecar params are `{ sessionKey, text,
uuid?, images? }` (P3-T20). The host remembers used ids per session (at most 10,000; the oldest
forgotten first).

## Tests

Rust, `app/src-tauri/tests/attachments.rs` (synthetic images built in the test: a 1×1 PNG, a
3×2 GIF, a 4×5 baseline JPEG, a 6×7 lossy and a 6×7 lossless WebP, and a 9000×10 PNG header):

- `sniffs_each_type_with_its_size`: each gives its media type, width and height.
- `names_never_decide_the_type`: a PNG's bytes added as `alpha.txt` are an image; text bytes added
  as `beta.png` (a drop) are a file; pasted text bytes are `NotImage`.
- `svg_is_not_an_image`: `<svg …>` bytes pasted → `NotImage`; dropped → a file.
- `limits_on_paste`: 5 MiB + 1 byte → `TooLarge`; the 9000 px PNG → `TooBig`.
- `oversized_drop_becomes_a_file`: a dropped 6 MiB PNG and the 9000 px PNG → file attachments,
  no preview.
- `pending_limits`: the 41st attachment, or images over 40 MiB pending → `SessionFull`.
- `bad_names_are_refused`: dropped files named with `\n`, `\u{1b}[31m` and `\u{202e}` → `BadName`.
- `paths_need_a_native_drop`: `claim` of a path never dropped → `NotDropped`; of a dropped path
  twice → the second `NotDropped`; after 61 s → `NotDropped`; one bad path in a list → nothing
  claimed.
- `take_is_all_or_nothing`: taking `[good, unknown]` → `Unknown` and `good` still pending; 11 ids
  → `TooMany`.
- `mentions_are_relative_inside_the_folder`: `src/beta.ts` inside → `@src/beta.ts`; a folder →
  `@src/`; outside → the absolute path; with a space → `@"dir with space/gamma.txt"`; on Windows
  relative mentions use `/`.
- `message_ids`: a canonical v4 id passes; upper case, version 1, braces and 35 characters fail.
- `preview_is_a_data_url`: an image attachment's preview starts `data:image/png;base64,` and
  decodes to its bytes; `Debug` of `Attachment` and `Taken` holds no image byte (only lengths).

Rust, `app/src-tauri/tests/agent_prompt_content.rs`, with `AgentHost` and the fake sidecar
(which echoes `session/prompt` params as a notice `prompt <json>`, image data replaced by its
length):

- `prompt_passes_uuid_and_images`: `prompt_with` text, a uuid and one PNG → the fake saw the
  text, the uuid and one image of the right type and length.
- `history_holds_no_image_data`: after that prompt, `history` has `userPrompt` with `uuid` and
  `images: [{ name, mediaType, bytes }]`, and no history entry contains the image's base64.
- `text_only_prompt_is_unchanged`: `prompt(key, "hi")` → params `{ sessionKey, text }` only.
- `reused_id_is_refused`: the same uuid twice in a session → the second is `UsedId`, nothing sent;
  the same uuid in another session passes.

## Steps

- [ ] Write the tests above, and the fake sidecar's echo, in a sparse worktree without
  implementation sources.
- [ ] Run `cargo nextest run -p peroun --test attachments --test agent_prompt_content`; they
  fail. Commit `test(P3-T23): …`.
- [ ] `sniff_image` and the header readers; the store; the drop log and the window event.
- [ ] The four commands, `agent_prompt` and `prompt_with`; `agent_close` drops the session's
  attachments.
- [ ] The tests pass; `cargo xtask check` passes; `cargo xtask windows-check` compiles.
- [ ] `feat(P3-T23): …`.
