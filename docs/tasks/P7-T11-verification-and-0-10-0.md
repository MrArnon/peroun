---
id: P7-T11
title: "Verification and 0.10.0"
plan: plan-7-packaging-and-release
status: todo
depends_on: [P7-T05, P7-T06, P7-T07, P7-T08, P7-T09, P7-T10]
test_commit: null
feat_commit: null
---

# P7-T11: Verification and 0.10.0

Runs on `main` after every lane of Plan 7 has merged. Every check is headless: the owner's window
rule holds (never take the active window from the owner's browser, never run a built app binary,
no app window, no visible browser). Tag and push without asking, as the owner said for each
release.

## Files

- Create: `docs/verification/plan-7.md`
- Modify: `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`,
  `docs/architecture.md`, `README.md`, `CHANGELOG.md`, `changelog.d/**` (fragments removed),
  `docs/tasks/*.md` front matter, and `docs/publishing.md` and `.github/workflows/release.yml` only
  if the dry run drops the arm64 AppImage
- Version 0.10.0 in the files the 0.9.0 release changed (`git show --stat be2a660`), plus
  `crates/peroun-winproc/Cargo.toml`
- Outside the repository: shots under `/tmp/peroun-7-shots/`, the private word list under `/tmp/`

## Behaviour

### Gates

- On merged `main`: `cargo xtask check`, `cargo xtask linux` and `cargo xtask windows-check`, each
  with its result and duration (run in the background with progress lines).
- The hosted Windows runner on `ci/p7-verify` (the merged `main`): green, with the coverage floor
  for `peroun-winproc`, `peroun-pty` and the core on Windows; the job and start-time tests by name.
- The `references` step with a private list: the orchestrator writes the names the owner rules
  forbid (employer and organisation names, tools, paths) to `/tmp/peroun-private-words.txt`,
  runs `PEROUN_PRIVATE_WORDS=/tmp/peroun-private-words.txt cargo xtask check --fast`, records only
  "no finding" or the paths and lines found (never a word), fixes any, and deletes the file. The
  words appear in no repository file, commit or message.
- The product-name sweep, as P6-T13 did: no brand name in the app's text, the demo or public
  text other than the one line under "Prerequisites".

### Release dry run

After the release commit (below) and before `main` is pushed: push that commit as
`ci/p7-release`, `gh workflow run release.yml --repo MrArnon/peroun --ref ci/p7-release`, watch it
with `gh run watch` (background, progress lines). Every build row is green and the publishing job
is skipped. Record each artifact's name and size. If the arm64 row cannot build the AppImage, set
its bundles to `deb,rpm`, say so in `docs/publishing.md` and in the 0.10.0 section of
`CHANGELOG.md`, commit `fix(P7-T11): build no AppImage on arm64 Linux`, and run the dry run again.

### apt layout check

With the dry run's two `.deb` files (`gh run download <run> --pattern 'bundles-*'`), `cargo xtask
apt-repo 0.10.0 <folder> /tmp/peroun-apt/download/apt`, and the debs copied to
`/tmp/peroun-apt/download/v0.10.0/`. In a `debian:bookworm-slim` container (headless), serve
`/tmp/peroun-apt` with `python3 -m http.server`, add a sources file with
`URIs: http://127.0.0.1:8000/download`, `Suites: apt/` and `Trusted: yes`, then
`apt-get update && apt-get install -y peroun` succeeds and `dpkg -s peroun` shows `Version:
0.10.0`. This checks the layout and the `Filename` paths; the signed, redirected repository is
the owner's check after publishing.

### Browser check

On the demo build, with the test browser driver headless: `demo.html?state=chat` in light and dark
at 1280×800. The page's icon link is `/favicon.svg`, its request answers 200 with an SVG type, and
no request leaves the app's origin. Shots to `/tmp/peroun-7-shots/`.

### Tables

- Binary: the release app binary on macOS arm64 against 0.9.0 (expected within 1 %).
- Installers: every file of the dry run against the 0.9.0 release's, and the new arm64 Linux
  files.

### Manual checks added to P2-T16

A "Process trees and release files (0.10.0)" list. On Windows: quit with a terminal tab running
`ping -t 127.0.0.1` and an agent session mid-turn, and Task Manager shows neither left; a tab
whose shell ran `start /b ping -t 127.0.0.1` and then `exit`, closed: the ping is gone; an agent
that exits by itself leaving a child: the child is gone at quit; a program that a tab starts in a
window (for example `notepad`) ends with the tab. Anywhere: `gh attestation verify` on a
downloaded release file; the arm64 `.deb` installed on an arm64 Linux machine; the apt repository
after the owner has published it.

### Documents

- `docs/verification/plan-7.md`, in the shape of `plan-6.md`: date, machine, commit range, plan
  link; features, tasks, gates, the Windows runner, the dry run, binary and installer tables, the
  apt and browser checks, findings; the manual checks added; known limits (the spec's
  [Limits](../specs/2026-12-29-packaging.md#limits), each as written there, replacing Plan 6's
  three Windows process lines); follow-ups (the plan's Deferred list); "Open: owner" (the spec's
  [Owner-run steps](../specs/2026-12-29-packaging.md#owner-run-steps), each with its
  `docs/publishing.md` section).
- `CONTEXT.md` gains Job object, Provenance attestation and Private word list;
  `docs/architecture.md` a "Process trees" part (Unix groups, Windows jobs, the one `unsafe`
  crate); `README.md` the Linux arm64 install lines, a "Checking a download" line with
  `gh attestation verify`, and its Windows limits updated; the "Not signed yet" note stays.

### Release

- `cargo xtask changelog 0.10.0`; delete the fragments it lists; version 0.10.0; `cargo xtask
  tasks`; P7-T05 to P7-T11 and the umbrella P7-T01 done.
- Commits, in order: `chore(P7-T11): release 0.10.0` (changelog, versions, task statuses); the
  dry run and the checks on it; then `docs(P7-T11): Plan 7 verification and manual checks` with
  their results.
- Push `main`, then `git tag v0.10.0 && git push origin v0.10.0`; watch the release workflow
  until it publishes "Peroun 0.10.0" with every file, `SHA256SUMS` and the attestations;
  `gh attestation verify` one downloaded file; then the tap and the bucket as
  `docs/publishing.md` says, and the README's download links in a `docs:` commit, pushed.
- The owner-run steps are not run.

## Tests

None new; the checklist above.

## Steps

- [ ] Gates on merged `main`; the Windows runner; the references step with the private list.
- [ ] Release commit; dry run; apt layout check; browser check; tables.
- [ ] Verification document, P2-T16 list, `CONTEXT.md`, architecture, README; the docs commit.
- [ ] Push, tag, release workflow, attestation check, tap, bucket, README links.
