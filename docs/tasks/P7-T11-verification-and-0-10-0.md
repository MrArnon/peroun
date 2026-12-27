---
id: P7-T11
title: "Verification and 0.10.0"
plan: plan-7-packaging-and-release
status: done
depends_on: [P7-T05, P7-T06, P7-T07, P7-T08, P7-T09, P7-T10]
test_commit: null
feat_commit: 7444ad1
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
- Outside the repository: shots under `/tmp/peroun-7-shots/`, the private word list under `/tmp/`,
  the apt check's files under `/tmp/peroun-apt/`; the branch `release-dry/0.10.0`, deleted once
  green

## Behaviour

### Gates

- On merged `main`: `cargo xtask check`, `cargo xtask linux` and `cargo xtask windows-check`, each
  with its result and duration (run in the background with progress lines).
- The hosted Windows runner on `ci/p7-verify` (the merged `main`): green, with the coverage floor
  for `peroun-winproc`, `peroun-pty` and the core on Windows, read as each job's conclusion
  through the public API (the logs need a token; the floor and the tests are steps of those jobs,
  so green means both passed); the job and start-time test names come from the lanes' records.
- The `references` step with a private list: the orchestrator writes the names the owner rules
  forbid (employer and organisation names, tools, paths) to `/tmp/peroun-private-words.txt`,
  runs `PEROUN_PRIVATE_WORDS=/tmp/peroun-private-words.txt cargo xtask check --fast`, records only
  "no finding" or the paths and lines found (never a word), fixes any, and deletes the file. The
  words appear in no repository file, commit or message.
- The product-name sweep, as P6-T13 did: no brand name in the app's text, the demo or public
  text other than the one line under "Prerequisites".

### No token

The orchestrator has no token and no `gh`: it pushes branches and tags, and reads the public API
with `curl` (unauthenticated, 60 requests an hour). It finds a run once from the runs list, then
polls only that run's `jobs_url`, every 3 minutes, sending the last answer's `ETag` as
`If-None-Match` (the service documents that a `304` answer does not count; the 3-minute interval
alone keeps it to 20 requests an hour), in the background with a
Monitor that prints each job's conclusion as it lands. After a `403` it waits until the
`x-ratelimit-reset` time before the next request. Anything that needs a token is listed
under the owner's steps (spec [Owner-run steps](../specs/2026-12-29-packaging.md#owner-run-steps)
item 6), never worked around.

### Release dry run

After the release commit (below) and before `main` is pushed: `git push origin
HEAD:refs/heads/release-dry/0.10.0`. Find the run with `GET
/repos/MrArnon/peroun/actions/runs?branch=release-dry/0.10.0&event=push`, follow its `jobs_url`
until every job is complete, and read each build job's annotations (`GET
/repos/MrArnon/peroun/check-runs/<job id>/annotations`): one `release file` notice per file with
its size. Every build row is green and the publishing job is skipped; the run uploads no artifact.
Record each file's name and size. If the arm64 row cannot build the AppImage, add `libfuse2` and
`APPIMAGE_EXTRACT_AND_RUN` as `docs/publishing.md` says and push the branch again; if it still
fails, set that row's bundles to `deb,rpm` (and its `files`), say so in `docs/publishing.md` and
in the 0.10.0 section of `CHANGELOG.md`, commit `fix(P7-T11): build no AppImage on arm64 Linux`,
and push the branch again. A job that failed for a runner's fault gets a new run by deleting the
branch and pushing it again (a rerun from the run's page needs a token). Delete the branch
once green (`git push origin :release-dry/0.10.0`). If the annotations endpoint asks for a token,
record the conclusions only; the names are still checked by the "Check the release files" step.

### Browser check

On the demo build, with the test browser driver headless: `demo.html?state=chat` in light and dark
at 1280×800. The page's icon link is `/favicon.svg`, its request answers 200 with an SVG type, and
no request leaves the app's origin. Shots to `/tmp/peroun-7-shots/`.

### Tables

- Binary: the release app binary on macOS arm64 against 0.9.0 (expected within 1 %).
- Installers, after the tag: every asset of the published 0.10.0 release against 0.9.0's, names
  and sizes from `GET /repos/MrArnon/peroun/releases/tags/v0.10.0` and `…/tags/v0.9.0` (public),
  and the new arm64 Linux files.

### After the release: attestations and the apt layout

- Attestations: for each line of the published `SHA256SUMS` (fetched with `curl` from the release's
  download address), `GET /repos/MrArnon/peroun/attestations/sha256:<hex>` answers at least one
  attestation, and so does `sha256:<hex>` of the `SHA256SUMS` file itself (attested with the rest,
  `subject-path: dist/*`). If the endpoint asks for a token, record that and leave the check to the
  owner (`gh attestation verify`).
- apt layout: `curl` the published `Peroun_0.10.0_amd64.deb` and `Peroun_0.10.0_arm64.deb` into
  one folder, `/tmp/peroun-apt/debs/`; `cargo xtask apt-repo 0.10.0 /tmp/peroun-apt/debs
  /tmp/peroun-apt/download/apt`; copy the two `.deb` files to `/tmp/peroun-apt/download/v0.10.0/`.
  In a `debian:bookworm-slim` container (headless) with `/tmp/peroun-apt` mounted read-only at
  `/srv`, a sources file with `Types: deb`, `URIs: file:/srv/download`, `Suites: apt/` and
  `Trusted: yes`; then `apt-get update && apt-get install -y peroun` succeeds and `dpkg -s
  peroun` shows `Version: 0.10.0`. A `file:` address needs no server inside the container, which
  has no `python3`. This checks the layout and the `Filename` paths; the signed repository behind
  the release page's redirect is the owner's check after publishing. A failure here is fixed in
  `xtask` and the owner's steps before the owner publishes; nothing a user sees has changed.

### Manual checks added to P2-T16

A "Process trees and release files (0.10.0)" list. On Windows: quit with a terminal tab running
`ping -t 127.0.0.1` and an agent session mid-turn, and Task Manager shows neither left; a tab
whose shell ran `start /b ping -t 127.0.0.1` and then `exit`, closed: the ping is gone; an agent
that exits by itself leaving a child: the child is gone at quit; a program that a tab starts in a
window (for example `notepad`) ends with the tab; in a tab running Git Bash, `git status` and
`node -v` work; an agent's shell tool runs a command (Git Bash on Windows); both while the job
exists. Anywhere: `gh attestation verify` on a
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
  through the public API until the release "Peroun 0.10.0" lists every file and `SHA256SUMS`
  (`GET /repos/MrArnon/peroun/releases/tags/v0.10.0`); then the installer table, the
  attestation lookup and the apt layout check above; then the tap and the bucket as
  `docs/publishing.md` says, and the README's download links in a `docs:` commit, pushed; the
  verification record gains these results in that commit.
- If the attestation or a publishing step fails on the tag, no release exists yet: delete the tag
  (`git push origin :refs/tags/v0.10.0` and `git tag -d v0.10.0`), fix on `main`, push, and tag
  again.
- The owner-run steps are not run.

## Tests

None new; the checklist above.

## Steps

- [ ] Gates on merged `main`; the Windows runner; the references step with the private list.
- [ ] Release commit; dry run from `release-dry/0.10.0`; browser check; binary table.
- [ ] Verification document, P2-T16 list, `CONTEXT.md`, architecture, README; the docs commit.
- [ ] Push, tag, release workflow; installer table, attestation lookup, apt layout check on the
  published files; tap, bucket, README links.
