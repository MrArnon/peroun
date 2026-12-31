# Contributing to Peroun

Thank you for helping. This guide covers setup, the way work is planned and tested, and what a
change needs before it is merged. By taking part you agree to follow the
[Code of Conduct](CODE_OF_CONDUCT.md).

## Before you start

- **Never paste session transcripts, logs from real agent sessions, personal or health data, or
  secrets** into issues, pull requests, tests or fixtures. Agent sessions often contain them. Test
  data must be synthetic.
- Security problems go through [SECURITY.md](SECURITY.md), not public issues.
- For anything larger than a small fix, open an issue first so the design can be agreed.

## Development setup

| OS | Steps |
| --- | --- |
| macOS | `xcode-select --install`, then `brew install rustup node && rustup default stable` |
| Windows | Install [rustup](https://rustup.rs) (MSVC toolchain), Node.js 22+, and the WebView2 runtime |
| Linux | Install rustup, Node.js 22+, and the Tauri packages listed at <https://tauri.app/start/prerequisites/> |

Then, from the repository root:

```sh
cargo xtask prereqs   # lists missing tools with install commands for your OS
cargo xtask hooks     # installs the pre-commit and commit-msg hooks
npm install
cargo xtask check     # the full quality gate
```

## Commands

Everything runs through `cargo xtask`, so the same commands work on every OS.

| Command | What it does |
| --- | --- |
| `cargo xtask check` | Full quality gate: formatting, linting, types, tests, coverage, licenses, docs, task files |
| `cargo xtask check --fast` | Formatters, linters and task files only (the pre-commit hook) |
| `cargo xtask tasks` | Validates `docs/tasks/` and regenerates the progress table |
| `cargo xtask prereqs` | Lists missing tools |
| `cargo xtask hooks` | Installs git hooks |
| `cargo xtask changelog <version>` | Assembles `changelog.d/` fragments into `CHANGELOG.md` |
| `cargo xtask notices` | Regenerates the dependency notices in `THIRD_PARTY_NOTICES.md` |
| `cargo xtask bundle-prep` | Builds and stages the sidecar and the helpers `peroun-key` and `peroun-mcp-env` for a release bundle; the portable zip carries both. At start, `install_helper` copies the bundled `peroun-mcp-env` to a folder in the local data folder that only the user can reach |
| `cargo xtask packages <version> <SHA256SUMS>` | Fills the Homebrew, Scoop and winget manifests |
| `cargo xtask linux` | Runs the gate in a Linux container |
| `cargo xtask windows-check` | Compiles for Windows in a container |

## Demo screens

`app/ui/demo.html` renders the real UI with synthetic data and a fake in place of the Tauri host,
so the look can be reviewed in a plain browser. It is for development only and never part of the
build. Start the dev server with `npm run --workspace app/ui dev`, then open
<http://localhost:1420/demo.html> for the list of states, or one state directly, such as
<http://localhost:1420/demo.html?state=chat&theme=dark>. States include `empty`, `chat`,
`attention`, `settings`, `new-session` and `profile-error`; the Plugins and MCP manager has its own,
such as `plugins`, `install-menu`, `mcp-servers` and `problem-marker`. The index lists them all.
The theme follows the system unless `theme=light` or `theme=dark` is given.

## How work is planned

- Design lives in [docs/specs/](docs/specs/), implementation plans in [docs/plans/](docs/plans/).
- Every unit of work is a task file in [docs/tasks/](docs/tasks/) with a status
  (`planned`, `todo`, `in-progress`, `blocked`, `done`), its dependencies and the commits that
  completed it. The [progress table](docs/tasks/README.md) is generated from these files.
- Decisions that are hard to reverse are recorded as [ADRs](docs/adr/).

## Test-driven development with blind tests

Peroun's tests are written before the code, by someone who has not seen the code. This keeps the
tests honest about behaviour rather than shaped around an implementation
([ADR 0005](docs/adr/0005-blind-test-tdd.md)).

1. **Write tests from the task, not the code.** The test author reads only the task file
   (Behaviour, Interfaces, Tests) and works in a checkout without implementation sources:

   ```sh
   git worktree add ../peroun-tests-<task-id> main
   git -C ../peroun-tests-<task-id> sparse-checkout set --no-cone \
     '/*' '!/crates/*/src/' '!/app/src-tauri/src/' '!/app/ui/src/' '!/xtask/src/' '!/sidecar/src/'
   ```

   Tests go under `crates/<crate>/tests/`, `app/src-tauri/tests/`, `app/ui/tests/` or
   `xtask/tests/`. Commit them as `test(<task-id>): …`.
2. **Confirm they fail** for the right reason (missing item or failed assertion).
3. **Implement** until they pass, without editing the tests. If a test looks wrong, raise it;
   don't change it in the same change. Commit as `feat(<task-id>): …`.
4. **Review** checks the behaviour against the task, that the tests are unchanged since the test
   commit, and that `cargo xtask check` passes.

AI agents follow the same protocol; see [AGENTS.md](AGENTS.md).

## Commits

- [Conventional Commits](https://www.conventionalcommits.org/): `type(scope): summary`, where type
  is one of `feat fix docs test refactor perf build ci chore revert` and the summary is at most
  72 characters. Use the task id as the scope when there is one, for example
  `feat(P1-T05): accumulate session metadata`.
- Sign off every commit (`git commit -s`) to certify the
  [Developer Certificate of Origin](https://developercertificate.org/). There is no CLA.
- Task ids belong in commit messages and task files, never in code or code comments.

## Code style

Formatters and linters decide style; `cargo xtask check` enforces them.

- **Rust:** rustfmt, clippy with warnings as errors, `unsafe_code` forbidden unless a crate is
  listed in [AGENTS.md](AGENTS.md) with the reason.
- **TypeScript, JavaScript, JSON:** Biome for formatting and linting, `tsc` in strict mode.
- **Markdown:** markdownlint. **TOML:** taplo. **Spelling:** typos. **CI workflows:** actionlint.
- Comments explain why, not what. No comments that restate the code.
- Code works on macOS, Windows and Linux. OS-specific code lives behind `#[cfg]` modules; build
  paths with `Path`/`PathBuf`, never string concatenation.

## Dependencies and licenses

Peroun is Apache-2.0. A dependency, or code copied from another project, must use one of these
licenses: MIT, Apache-2.0 (with or without LLVM exception), BSD-2-Clause, BSD-3-Clause, ISC, 0BSD,
Zlib, Unicode-3.0, Unicode-DFS-2016, CC0-1.0, Unlicense, BlueOak-1.0.0, BSL-1.0, or MPL-2.0 (as
an unmodified dependency only). Everything else, including GPL, LGPL and AGPL, is not accepted.
`cargo xtask check` enforces this for Rust and npm dependencies. Copied code is credited in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), whose dependency section `cargo xtask notices`
regenerates; the gate fails when it is out of date. Exceptions need an ADR; the current ones are
in [ADR 0007](docs/adr/0007-dev-tooling-license-exceptions.md) (development tooling) and
[ADR 0008](docs/adr/0008-agent-sdk-production-exception.md) (the SDK and its platform
packages, the one production exception).

## Container images

The gate's images in [xtask/docker/](xtask/docker/) name each base image by tag and digest, and
check every download against a pinned SHA-256; the `image pins` step of `cargo xtask check`
enforces both.

- **Digest:** `docker buildx imagetools inspect <image>:<tag>` prints the digest of the
  multi-platform index on its `Digest:` line; the `FROM` line names `<image>:<tag>@<digest>`.
- **Checksum:** take the SHA-256 per architecture from the release's checksum file when it has
  one, or run `sha256sum <archive>` on the downloaded archive and compare it with the release
  page; the Dockerfile holds one value per architecture and checks it with `sha256sum -c`.
- The dependency bot proposes new digests weekly, never a major `node` line; a new tool version
  needs its checksums refreshed by hand in the same change.

## Changelog

User-visible changes add a fragment to [changelog.d/](changelog.d/): a file named
`<short-name>.<added|changed|fixed|removed|security>.md` with one line per change. Fragments are
assembled into [CHANGELOG.md](CHANGELOG.md) at release.

## Pull requests

Fill in the pull request template. A change is ready when:

- `cargo xtask check` passes locally and in CI on all three OSes;
- tests were written first and are unchanged by the implementation commit;
- the task file is updated, and a changelog fragment is added for user-visible changes;
- new dependencies are on the license allowlist;
- docs and ADRs are updated where behaviour or decisions changed.
