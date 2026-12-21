---
id: P1-T14
title: "Terminal tab and resume"
plan: plan-1-foundation
status: in-progress
depends_on: [P1-T03, P1-T13]
test_commit: 268bbb4
feat_commit: null
---

# P1-T14: Terminal tab and resume

**Files:** `crates/simargl-pty/src/{lib.rs,bin/pty_echo.rs}`, `app/src-tauri/src/pty.rs`,
`app/ui/src/TerminalTab.tsx`; Tests: `crates/simargl-pty/tests/pty.rs`, `app/src-tauri/tests/resume.rs`,
`app/ui/tests/TerminalTab.test.tsx`

**Interfaces (Produces):**

```rust
pub struct PtySpec { pub program: PathBuf, pub args: Vec<String>, pub cwd: PathBuf,
    pub env: Vec<(String, String)>, pub cols: u16, pub rows: u16 }
pub struct Pty;
impl Pty {
    pub fn spawn(spec: PtySpec, on_output: impl Fn(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Option<i32>) + Send + 'static) -> std::io::Result<Pty>;
    pub fn write(&self, data: &[u8]) -> std::io::Result<()>;
    pub fn resize(&self, cols: u16, rows: u16) -> std::io::Result<()>;
    pub fn kill(&self) -> std::io::Result<()>;
}
pub enum ResumeError { Subagent, ClaudeNotFound }
pub fn resume_spec(claude: &Path, session: &SessionMeta, home: &Path, cols: u16, rows: u16) -> Result<PtySpec, ResumeError>
```

Tauri: `pty_open_resume(session_id: String, cols: u16, rows: u16) -> Result<String, String>` (pty
id), `pty_write(id, data_base64)`, `pty_resize(id, cols, rows)`, `pty_close(id)`; events `pty-data`
`{ id, dataBase64 }`, `pty-exit` `{ id, code }`. UI `<TerminalTab ptyId={string} />` (xterm + fit
addon); transcript header button "Open in terminal".

**Behaviour:** `pty_echo` helper (via `CARGO_BIN_EXE_pty_echo`) prints `ready`, echoes each input
line upper-cased, prints its terminal size on `size`, exits 0 on `exit`. `resume_spec`: args
`["--resume", id]`; cwd = session `cwd` if it exists, else `home`; subagent → `Subagent` (button
disabled: "resume the parent"); missing claude → `ClaudeNotFound` (UI shows where it looked).

**Tests:** `echoes_uppercased`, `resize_reported`, `exit_code_reported`, `kill_stops_process`;
`args_and_cwd`, `missing_cwd_falls_back_to_home`, `subagent_rejected`; UI
`writes_keystrokes_via_api`, `renders_incoming_data`, `open_in_terminal_disabled_for_subagent`.

- [ ] Blind-test protocol → green → check → task file done.
