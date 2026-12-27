# Plan 7 verification (0.10.0 packaging and release)

- Date: 2026-12-27
- Machine: an Apple-silicon Mac (macOS arm64); Linux in the `cargo xtask linux` container; the
  Windows build through `cargo xtask windows-check`, and the Windows process tests on the hosted
  Windows runner; the demo build in the test browser driver's headless engine, with no visible
  browser and no app window
- Commit range: from the design (`beca79461f1d6310254506c039bc41568e714d38`, on `lane/p7-design`)
  through the interfaces (`lane/p7-0`), the five lanes and the fix wave, merged at
  `lane/p7-int` `714c065`, then into `main` with the verification commits after it
- Plan: [plan-7-packaging-and-release.md](../plans/plan-7-packaging-and-release.md); spec:
  [packaging](../specs/2026-12-29-packaging.md); tasks P7-T05 to P7-T11, with P7-T04 and the
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md) rows left to the maintainer
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used. Checks that need a real Windows desktop are rows
  of P2-T16.

## Features

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Windows process trees | P7-T05, T06, T07, T08 | The sidecar and each terminal tab run in a job object: quitting, a sidecar end or closing a tab ends every program they started, also those left behind |
| Repository gates | P7-T09 | `references`, `image pins`, `unsafe code` and `brand files` steps in `cargo xtask check`; the page icon is Peroun's mark |
| Release | P7-T10 | arm64 Linux files, provenance attestations for every release file, the `release-dry/**` dry run, `cargo xtask apt-repo` |

## Gates

| Check | Commit | Result |
| --- | --- | --- |
| `cargo xtask check` (macOS) | `2bcfd57` | Pass, 589.5 s, 1,460 tests |
| `cargo xtask windows-check` | `2bcfd57` | Pass |
| `cargo xtask linux` | `714c065` | Pass, 904.3 s, 1,464 tests (an earlier run ran out of disk in the container while linking; rerun after clearing Peroun's own volumes) |
| `cargo xtask check --fast` on merged `main` | `787cd7b` and the release commit | Pass |
| Hosted CI, all three OSes | `ci/p7-int-2bcfd57` | Pass, including the Windows coverage floors for `peroun-winproc`, `peroun-pty` and the core |
| Hosted CI, lanes | `ci/p7-a`, `ci/p7-b`, `ci/p7-c` | Windows passed on every lane; `ci/p7-b` failed one macOS timing check (below), `ci/p7-c`'s macOS job was cancelled for want of a runner |
| `references` with the private word list | `787cd7b` | No finding; the list file was deleted afterwards |
| Product-name sweep of lines added since 0.9.0 | `main` | Pass: the hits are identifiers (the allowed commit-trailer address, synthetic test paths, demo data keys, agent commands in code spans) |

## Binary

`cargo build --release -p peroun --features tauri/custom-protocol` after the UI build, as in
Plans 4 to 6. Only the file size was read.

| Build | `target/release/peroun` | Change |
| --- | --- | --- |
| 0.9.0 (Plan 6 record) | 14,557,984 B | — |
| 0.10.0 merged `main` | 14,557,984 B | 0 B; the new process code builds only for Windows (177 s warm build) |

## Browser check

Demo build (`demo.html?state=chat`) at 1280×800, light and dark, headless:

| Check | Result |
| --- | --- |
| One icon link, `/favicon.svg` | Pass in both schemes |
| The icon answers 200 with `image/svg+xml` | Pass (fetched by the script from the page; the headless engine does not request icons on its own) |
| No request leaves the app's origin | Pass: 18 requests per scheme, all local; no 4xx or 5xx, no console errors |

## Final review

Three reviewers on `lane/p7-int` `2bcfd57`: Windows process control Ready (3 Minor), gates Ready
with fixes (1 Important, 7 Minor), security Ready (6 Minor). The Important finding: the unsafe
code step did not check that the workspace still forbids `unsafe_code`; fixed with a test that
failed before. Every Minor finding was fixed in the same wave (home folders in any case, masking
parts of listed words, `ADD` downloads and `COPY --from=` images, the release shape test, the
sidecar no-window test, `process_ids` at its cap, docs). The spec records the changes under
"Amendments from the final review".

## Rulings

- The release dry run is started by pushing a `release-dry/**` branch, and publishing runs only on
  `v*` tags: a manual run needs a token the maintainer's automation does not have.
- The stubborn-sidecar shutdown is bounded by the sidecar stop grace plus the kill grace.
- A clippy-only edit to a frozen Windows test file in lane C was accepted as harness mechanics.
- `agent_acp_quit` waits up to 3 s instead of 500 ms for the agent trees after shutdown: on a
  loaded hosted macOS runner the kill's delivery took longer; shutdown ends every recorded agent
  tree before it returns on every path.

## Manual checks added

"Process trees and release files (0.10.0)" in P2-T16: quitting with a terminal ping and an agent
mid-turn, a shell's background program after `exit`, an agent's leftover child, a windowed
program, Git Bash in a tab and in an agent's shell tool, `gh attestation verify`, the arm64 `.deb`
on arm64 Linux and the apt repository once published.

## Release

| Step | Result |
| --- | --- |
| Dry run on `release-dry/0.10.0` (run 52088763377) | Pass: every build row green, publishing skipped. Files: arm64 deb 11,852,934 B, aarch64 AppImage 87,521,800 B, aarch64 rpm 11,856,232 B; x64 dmg 10,038,345 B, aarch64 dmg 9,389,081 B; amd64 deb 12,234,798 B, amd64 AppImage 89,844,216 B, x86_64 rpm 12,238,643 B; msi 10,960,896 B, setup.exe 7,613,534 B, portable zip 11,008,325 B. The arm64 AppImage built, so no row changed |
| Release workflow publishes "Peroun 0.10.0" | Published with 12 files after one rerun (the first run's macOS build was cancelled for want of a runner; the tag was pushed again on the same commit): aarch64 dmg 9,389,068 B, x64 dmg 10,038,283 B, setup.exe 7,613,239 B, msi 10,956,800 B, portable zip 11,010,028 B, amd64 deb 12,234,794 B, arm64 deb 11,852,914 B, x86_64 rpm 12,238,642 B, aarch64 rpm 11,856,251 B, amd64 AppImage 89,844,216 B, aarch64 AppImage 87,521,800 B, `SHA256SUMS`; the tap and the bucket point at 0.10.0 |
| Attestations for each `SHA256SUMS` line | Pass: the public attestations endpoint answers 200 with an attestation for all 11 files and for `SHA256SUMS` itself |
| apt layout in a container | Pass: `apt-get install peroun` from the flat layout in `debian:bookworm-slim` (arm64) installs `Version: 0.10.0`. The layout lived under `target/peroun-apt/`, not `/tmp`, because the container VM shares only the home folder. apt warned that `Release` named no distribution; `apt-repo` now writes `Suite: apt/`, after which `apt-get update` gives no warning |

## Open: maintainer

- P7-T04 and the P2-T16 rows above, on a real Windows desktop and an arm64 Linux machine.
- The winget submission, the apt signing key and publishing the signed repository, the signing
  secrets, and the private word list kept outside the repository.
