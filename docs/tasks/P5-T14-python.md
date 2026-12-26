---
id: P5-T14
title: "Python"
plan: plan-5-editor
status: done
depends_on: [P5-T07]
test_commit: ca62611213ea282fc86a5f79fbf68a2061debf4e
feat_commit: f70ee9c692f2af19f390af6be766fca260ced367
---

# P5-T14: Python

Lane L, first; starts after lane D has merged, since its integration test drives the real client.
It adds the Python row to the language table, the `cargo xtask lsp` command that installs pinned
servers and runs the language integration tests, and the CI job that runs it. Later language
tasks add their rows and installs in the same shape.

## Files

- Modify: `crates/peroun-lsp/src/languages/mod.rs` (the stub), `xtask/src/lsp.rs` (the stub),
  `.github/workflows/ci.yml` (the `lsp` job)
- Create: `crates/peroun-lsp/src/languages/python.rs`
- Tests: `crates/peroun-lsp/tests/lang_python.rs`, `xtask/tests/lsp_installs.rs`, and the sample
  project `fixtures/editor/lsp/python/` the test author writes
- Changelog: none (P5-T09's fragment covers language features; P5-T19 lists the languages)

## Behaviour

- **Row** (`languages/python.rs`): group `python`, name "Python", files `py` and `pyi` (`python`),
  programs `basedpyright-langserver` then `pyright-langserver`, args `--stdio`, root markers
  `pyproject.toml`, `setup.py`, `setup.cfg`, `pyrightconfig.json`, `requirements.txt`, not
  topmost, hint `npm install -g basedpyright` (or `pip install basedpyright`), settings `{}` (the
  server's own defaults; the project's configuration files decide), init options `{}`.
  `languages::rows()` answers the rows in the spec's priority order; this task adds the first.
- **`cargo xtask lsp`** (`xtask/src/lsp.rs`):
  - `cargo xtask lsp --install <group>…|all` installs each group's pinned servers into
    `target/lsp-servers/<group>/` with its installer: `npm` (`npm install --prefix <dir>
    <package>@<version>`, its programs in `<dir>/node_modules/.bin`), `dotnet` (`dotnet tool
    install --tool-path <dir> <package> --version <version>`), `rustup` (`rustup component add
    <component>`, the program from `rustup which`), `system` (nothing installed; the program must
    already be on the `PATH`, with its version printed). Python: `npm`, `basedpyright` 1.40.2
    (P5-S1's E7: the newest at least 14 days old on 2026-12-26; it answered `initialize`, published
    the sample's diagnostic in 0.2 s and a definition, 143 MiB resident, on macOS and Linux; the
    pip package runs the same server under a Python wrapper).
  - `cargo xtask lsp <group>…|all` puts each group's program folders first on the `PATH` and runs
    `cargo nextest run -p peroun-lsp --run-ignored only -E 'binary(lang_<group>)'` per group,
    printing one line per group ("python: passed in 14 s", "csharp: failed: …"), and fails when any
    failed. A group whose program is not found fails with "server not installed; run cargo xtask
    lsp --install <group>".
  - The install table is a `const` list of `(group, installer, package, version)`; versions are
    exact (no ranges, no `latest`).
- **CI.** A job `lsp` on the Linux runner: the toolchain, `node`, then `cargo xtask lsp --install
  all` and `cargo xtask lsp all`; it needs no secret and runs on pushes and pull requests like
  `check`. Network use is limited to installing the pinned servers.
- **Cheap rule** (spec, section 8), checked and recorded in this task's commit message on macOS and
  in the Linux container: one install command; starts from the row; the sample's diagnostic and
  definition within 60 s; no client code beyond the row. If any fails, the row does not land: write
  the reason under a `## Stopped` heading here, set this task and every later language task
  `planned` in plan `plan-5b-editor-follow-up` (their reason "after Python stopped"), drop them from
  P5-T19's `depends_on`, and tell the orchestrator; `cargo xtask lsp` and the CI job still land,
  with an empty group list.

## Sample project (`fixtures/editor/lsp/python/`, synthetic)

`pyproject.toml` (`[project]` with `name = "fake-sample"`), `lib.py`:

```python
def greet(name: str) -> str:
    return "hello " + name
```

and `main.py`:

```python
from lib import greet

greet(42)
```

The server reports an error on line 3 (0-based 2) of `main.py` (an `int` where `str` is
expected); the definition of `greet` at line 3, character 0 is `lib.py` line 1 (0-based 0).

## Interfaces

```rust
// peroun-lsp::languages
pub fn rows() -> Vec<crate::table::Row>;      // priority order
pub mod python { pub fn row() -> crate::table::Row; }
// xtask/src/lsp.rs
pub enum Installer { Npm, Dotnet, Rustup, System }
pub struct Install { pub group: &'static str, pub installer: Installer,
    pub package: &'static str, pub version: &'static str }
pub const INSTALLS: &[Install];
pub fn run(root: &Path, args: &[&str]) -> Result<(), String>;
```

The language test finds the program with `peroun_lsp::table::find_program` on the process's
`PATH`, which `cargo xtask lsp` sets.

## Tests

Rust, `crates/peroun-lsp/tests/lang_python.rs`:

- `python_row`: `rows()` holds a `python` row first with the files, programs (in order), args,
  markers and hint above, `settings()` and `init_options()` empty objects.
- `python_sample` (`#[ignore = "needs a Python language server; run cargo xtask lsp python"]`):
  `sample::check` on the sample with the found program → a diagnostic with severity `Error` on
  line 2 (0-based) of `main.py`, and a definition target in `lib.py` at line 0; a missing program
  fails the test with the hint.

Rust, `xtask/tests/lsp_installs.rs`:

- `lsp_installs_are_pinned`: every entry of `INSTALLS` has an exact version (digits and dots, or
  the form its installer needs; never empty, `*`, `latest` or a range), and every group in
  `peroun_lsp::languages::rows()` but those installed by `System` has an entry.
- `unknown_groups_are_refused`: `run(root, ["--install", "cobol"])` fails naming the group.

## Steps

- [ ] Write the tests and the sample in a sparse worktree; run `cargo nextest run -p peroun-lsp
  --test lang_python` and `cargo nextest run -p xtask --test lsp_installs`; they fail. Commit
  `test(P5-T14): …`.
- [ ] The row, `cargo xtask lsp` with its install table, the CI job.
- [ ] `cargo xtask lsp --install python`, `cargo xtask lsp python` on macOS and in the Linux
  container; the cheap rule's record in the commit message (install time, time to the diagnostic,
  memory).
- [ ] `cargo xtask check` passes (the sample test shows as ignored).
- [ ] `feat(P5-T14): …`.
