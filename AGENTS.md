# Instructions for AI coding agents

These rules apply to any AI agent changing this repository, whoever makes it. Human contributors
follow the same rules through [CONTRIBUTING.md](CONTRIBUTING.md).

## Where things are

| Path | Contents |
| --- | --- |
| `docs/specs/` | Approved designs. The current one is `2026-12-21-design.md` |
| `docs/plans/` | Implementation plans, one per phase |
| `docs/tasks/` | One file per task: front matter (status, dependencies, commits) and the task |
| `docs/adr/` | Architecture decision records |
| `docs/spikes/` | Results of throwaway experiments |
| `CONTEXT.md` | Vocabulary. Use these terms in code, docs and messages |
| `crates/` | Rust library crates (`peroun-*`) |
| `app/src-tauri/` | Tauri shell (Rust) |
| `app/ui/` | React + TypeScript front end |
| `xtask/` | Repository tooling (`cargo xtask …`) |
| `fixtures/` | Synthetic test data shared between crates |

## Commands

- `cargo xtask check` before every commit you hand over; it must pass.
- `cargo xtask check --fast` while iterating.
- `cargo xtask tasks` after changing any task file.

## Hard rules

1. **Blind tests.** When asked to write tests for a task, work only from the task file in a sparse
   checkout without implementation sources (see CONTRIBUTING.md). Do not open, search or ask about
   files under `crates/*/src/`, `app/src-tauri/src/`, `app/ui/src/`, `xtask/src/` or
   `sidecar/src/`. When
   implementing, never edit test or fixture files; report a test you believe is wrong.
2. **Licenses.** Add only dependencies on the allowlist in CONTRIBUTING.md. Never read, copy or
   paraphrase code from projects outside it. In particular, do not open the source of opcode
   (AGPL-3.0) or Zed (GPL-3.0). Credit any copied code in `THIRD_PARTY_NOTICES.md`.
3. **No real data.** Never copy content from real agent session files (for example under
   `~/.claude/projects`) into tests, fixtures, docs or messages. They may contain personal or
   health data and secrets. Write synthetic data that has the same shape.
4. **No network or telemetry** in the app's own code.
5. **Cross-platform.** macOS, Windows and Linux. OS-specific code only inside `#[cfg]` modules;
   paths with `Path`/`PathBuf`; tolerate CRLF.
6. **Comments** say why, briefly, only where the code cannot. No task ids or ticket keys in code
   or comments.
7. **Commits:** Conventional Commits with the task id as scope, signed off (`git commit -s`).

## Updating task files

The orchestrating agent (or the maintainer) updates the front matter of `docs/tasks/<id>-*.md`:

| Event | Change |
| --- | --- |
| Tests committed and confirmed failing | `status: in-progress`, `test_commit: <sha>` |
| Blocked on something outside the task | `status: blocked`, reason added under a `## Blocked` heading |
| Implementation reviewed and approved | `status: done`, `feat_commit: <sha>`, step checkboxes ticked |

Then run `cargo xtask tasks` and commit as `chore(<id>): …`.

## Unsafe code

`unsafe_code` is forbidden workspace-wide. A crate that needs it (for example an OS integration
crate calling a platform API) is listed here with the reason before it is added, and the gate's
`unsafe code` step checks this table.

| Crate | Files | Reason |
| --- | --- | --- |
| `peroun-winproc` | `crates/peroun-winproc/src/windows.rs`, `crates/peroun-winproc/src/thumbnail.rs`, `crates/peroun-winproc/src/open_with.rs`, `crates/peroun-winproc/src/pipe.rs`, `crates/peroun-winproc/src/power.rs` | Windows job objects and process creation times, the shell's image factory, a COM interface no allowlisted crate wraps safely, the shell's "Open with" dialog, a named pipe only the current user may open, and the system's keep-awake call ([ADR 0017](docs/adr/0017-windows-process-control.md)) |
| `peroun-reader` | `crates/peroun-reader/src/alloc.rs` | The reader's global allocator, which ends the program with a plain exit instead of an abort when its memory cap refuses an allocation |
