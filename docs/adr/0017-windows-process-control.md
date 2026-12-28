# 0017: Windows process control

- Status: accepted
- Date: 2026-12-29

## Context and problem

On Windows, Peroun can end a process tree only by its root pid today (`taskkill /T`): what a
detached program, a window program or a program whose parent has exited leaves running survives
a stop, a crash and a quit. Each process start time costs a `powershell.exe` run of 1 to 3 s, long
enough for the app to exit before the tree is ended. Job objects end a whole tree and
`GetProcessTimes` answers a start time at once, but both are system calls that Rust can make only
in `unsafe` code, and the workspace forbids `unsafe` code.

## Options considered

- **Keep `taskkill /T` and `powershell.exe`.** No new code, and the limits above stay.
- **The `windows` bindings the app already uses.** Their job and process functions are
  `unsafe fn` too, so no `unsafe` is saved.
- **A job-wrapper crate.** New third-party code to review and keep up to date.
- **Std's `OwnedHandle` for the handles.** Building one from a raw handle is one more `unsafe`
  per handle.
- **An own crate over `windows-sys`, with a private handle type over the integer value.** Chosen.

## Decision

1. **One crate, `peroun-winproc`, over `windows-sys` 0.61, holds the workspace's only `unsafe`
   code.** `windows-sys` is already in the lock under MIT OR Apache-2.0, so no new third-party
   code ships; no crate on the allowlist wraps both job objects and process creation times
   safely. AGENTS.md lists the crate under "Unsafe code" before it is added.
2. **One job per sidecar process and one per terminal tab**, not one per agent through a launcher
   program. What an agent left after exiting by itself lives until its sidecar ends.
3. **Jobs end on close and permit no breakaway.** A crash or kill of the app then ends every
   child.
4. **A process joins its job right after it starts, by pid.** The spawner holds the process
   handle, so the pid cannot be reused; a child started in those microseconds escapes.
5. **Start times by `GetProcessTimes`;** the `powershell.exe` path is removed.
6. **The crate's rules.**
   - Its system calls are in one file, `crates/peroun-winproc/src/windows.rs`, compiled only on
     Windows and starting with `#![allow(unsafe_code)]`; `src/lib.rs` holds plain arithmetic,
     compiled and tested on every system.
   - One call per `unsafe` block, each with a `// SAFETY:` comment.
   - Handles are owned by a private type over the handle's integer value, closed on drop, neither
     `Clone` nor `Copy`; `Job` is `Send` and `Sync` without an `unsafe impl`.
   - A job is created with a null security-attributes pointer, so its handle is not inherited by
     children: an inherited copy would keep the job open after the app ends.
   - The crate has no `[lints] workspace = true` but its own tables: the workspace's lints with
     `unsafe_code = "deny"` in place of `"forbid"`, and clippy's `undocumented_unsafe_blocks` and
     `multiple_unsafe_ops_per_block` at `"deny"`:

     ```toml
     [lints.rust]
     unsafe_code = "deny"
     rust_2018_idioms = { level = "warn", priority = -1 }
     unused_qualifications = "warn"

     [lints.clippy]
     dbg_macro = "warn"
     todo = "warn"
     unimplemented = "warn"
     undocumented_unsafe_blocks = "deny"
     multiple_unsafe_ops_per_block = "deny"
     ```

   - The gate's `unsafe code` step checks the AGENTS.md table, every member's lints, and that no
     file outside the table's Files column holds `unsafe` code or lowers the lint.
7. **The runtime's nested jobs.** `node`'s process library, `libuv`, puts each non-detached child
   of a `node` process into a job of its own that allows silent breakaway. Under the system's rule
   for [nested jobs](https://learn.microsoft.com/windows/win32/procthread/nested-jobs), a
   grandchild that breaks away then climbs out of every job up the chain that permits breakaway,
   until it reaches one that does not. Peroun's jobs permit none, so the climb stops there and what
   an agent's tools start stays in Peroun's job.

## Consequences

- About 150 lines of `unsafe` code are Peroun's; a mistake there can crash the app on Windows, so
  the file is the first focus of review.
- A program that asks to break away (`CREATE_BREAKAWAY_FROM_JOB`) cannot leave Peroun's job. When
  its parent runs under `node`'s own job (most tools an agent runs), it starts and stays in the
  job. When its parent is directly in Peroun's job (a tab's shell and what that shell starts
  itself), its start fails with access denied, shown only as that program's own error; Peroun
  logs nothing. Such a program is started from outside Peroun.
- What an agent left running after it exited by itself ends with its sidecar, not when its
  session closes.
- A child that a terminal tab's program starts before the core adds the program to its job is
  outside the job, and `taskkill /T` no longer runs when the job exists, so that child outlives
  the tab.
- When a job cannot be made or joined, that sidecar or tab ends its tree as before, with the old
  limits.
- Language servers, CLI runs and git runs still end through `taskkill /T`.

## Amendment: the shell's image factory

The viewers' system preview on Windows asks the shell for a still image of a file through
`IShellItemImageFactory`, a COM interface. No allowlisted crate wraps it safely, so
`crates/peroun-winproc/src/thumbnail.rs` calls it through the `windows` crate (0.62, with
`Win32_Foundation`, `Win32_UI_Shell`, `Win32_System_Com`, `Win32_Graphics_Gdi`,
`Win32_Storage_FileSystem` and `Win32_System_SystemServices`, the last for
`IShellItem::GetAttributes` and `SFGAO_LINK`, so shell links are refused) and encodes the
bitmap with `png` (0.18). The file joins `windows.rs` in the AGENTS.md unsafe-code table under
the same lints. The call runs in the
reader process, inside a job of its own with its memory and process limits, never in the app's
process; a file whose attributes say its bytes live elsewhere (offline or recalled on access) is
not asked for, so a preview never fetches it.

- Cost: a second `unsafe` file to review, and the COM rules (one apartment a thread, released
  interfaces) are Peroun's to keep.
