# 0019: Git steps

- Status: accepted
- Date: 2026-12-30

## Context and problem

The Changes view stages, unstages and discards files and single hunks. These steps write the
index and the work tree, run the repository's own hooks and filters, and take paths and hunk
choices from a webview that is not trusted ([ADR 0013](0013-viewer-file-access.md),
[ADR 0014](0014-editor-writes.md)). A discard loses the owner's work if it goes wrong, and a git
program left running holds the index lock.

## Options considered

- **The page builds a patch and the core applies it.** The page would send patch text, which the
  core cannot tell from any other patch.
- **The core rewrites the index itself.** It would have to follow every git setting that changes
  how files are staged (filters, line ends, submodules), and get each one right.
- **The core runs git by argument list, and a hunk step applies the bytes git printed, checked
  against the hunk the page showed.** Chosen.

## Decision

1. **One runner.** Every writing step runs git by argument list, in the repository's top folder,
   with the fsmonitor and prompts switched off, the redirecting variables removed, no editor and
   no merge message editor. It runs in its own process session (Unix) or job object (Windows), so
   a time limit or a stop ends git with every hook and helper it started. Output and errors are
   read through one pipe, in the order printed, colour codes removed, the last 128 KiB kept. A lock
   that appears during a stopped step is named; Peroun never removes a lock.
2. **One step per repository.** A second step in the same top folder, from any session folder in
   it, answers "Git is busy in this repository; try again".
3. **Paths are checked before git sees them.** Relative, no `..` above the session's folder, no
   `.git` component, the parent resolved inside the folder and the final name never resolved; not
   a folder on disk (a submodule excepted), not only a prefix of index entries, not ignored, at
   most 2,000. They reach git on standard input (`--pathspec-from-file=- --pathspec-file-nul`,
   so no command line limit applies) with `--literal-pathspecs`, relative to the top folder.
4. **A hunk step applies exactly the bytes it checked.** The page sends a path, a hunk index and
   the hunk's id. The core runs the side's diff again with its prefixes pinned, takes that hunk's
   raw bytes with its file header, and applies them only when their id still equals the one sent.
   Untracked, binary and too large files, conflicts, mode changes, renames, copies, links and
   submodules are refused ("Use the file's own actions").
5. **A discard keeps the owner's version.** The core asks first, then sends each current file to
   the Trash, and only then lets git restore the tracked ones. A hunk's discard sends a copy of the
   file to the Trash first. A link goes to the Trash as the link; nothing is read or copied through
   a link. When the Trash refuses midway, the files already sent are restored and the answer names
   what was done and what was left.
6. **The crates split the work.** `peroun-git` has the plain functions over a checked top folder;
   the known-folder checks, the question, the Trash, the masking and the failure codes live in the
   app's `editor/scm.rs`.
7. **Hooks run as git runs them.** No step passes `--no-verify` or overrides `core.hooksPath`; a
   commit message reaches git only on standard input. Git never names a failing hook, so the core
   notes the step's runnable hooks (in the folder `git rev-parse --git-path hooks` names) before it
   runs, and names the first of them when git fails without a line of its own (`fatal:`, a
   rejected push, local changes in the way).
8. **Push names its refspec and never forces.** A push sends `HEAD` to the upstream's branch, or
   publishes it under its own name with `--set-upstream`, after `--end-of-options`, with tags and
   submodules left out; a configured force, mirror or matching push never applies. Pull only
   fast-forwards.
9. **Network steps cannot wait on a terminal.** Push, pull and fetch run in a new session with
   standard input closed, prompts off and `SSH_ASKPASS_REQUIRE=never`; a needed sign-in fails at
   once and says to sign in from a terminal. Reads set `GIT_NO_LAZY_FETCH=1`.

## Consequences

- A step's output may show a hook's own lines; it is masked before it reaches the page.
- A program a hook starts outside the process session or job object outlives a stopped step.
- The number of paths in one step is bounded by the command line as well as by the 2,000 cap.
- A hook that fails with git's own `fatal:` line reads as a plain failure, its output still shown.
- Amending a pushed commit, merging and rebasing need a terminal.
