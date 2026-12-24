---
id: P7-T02
title: "First public release (0.4.1)"
plan: plan-7-packaging-and-release
status: done
depends_on: [P2-T35]
test_commit: null
feat_commit: d18efc1
---

# P7-T02: First public release (0.4.1)

The first version published on GitHub. It may be imperfect; it must install on every OS.

## Release build

- A release workflow runs on a pushed `v*` tag. It uses GitHub's macOS, Windows and Linux runners,
  with actions pinned by SHA and least-privilege permissions. It builds:
  - macOS: `.dmg` for Apple silicon and Intel;
  - Windows: `.msi` and NSIS setup `.exe`;
  - Linux: `.deb`, `.rpm` and AppImage.
- The workflow attaches the files and a `SHA256SUMS` file to a GitHub Release whose notes come
  from CHANGELOG.md.
- Builds are unsigned. No paid services (user decision 2026-12-24). Signing is listed as future
  work in the README; the workflow keeps an optional signing path that stays off without secrets.
- THIRD_PARTY_NOTICES.md is generated from the Rust and npm dependency metadata and ships in the
  bundles.

## One-command installs

- macOS: `brew tap mrarnon/tap`, `brew trust mrarnon/tap`, then `brew install --cask peroun`,
  from the user's tap repository.
- Windows: `scoop bucket add peroun https://github.com/MrArnon/scoop-bucket`, then
  `scoop install peroun`.
- Windows, later: winget, after Microsoft's review. The manifest is prepared now.
- Linux: `.deb` / `.rpm` / AppImage from the release page, with one install command each.
- Building from source remains the alternative.
- The cask and the bucket manifest are generated from the release checksums.

## README

- Public README as described in P7-T01: a plain description, no emojis, no products named
  except Claude Code, badges, topics and screenshots in both themes.
- An install section per OS.
- A "Not signed yet" note that gives the first-launch steps for macOS and Windows and lists
  signing as future work.
- The short non-affiliation line.

## Fixes that ship with it

- "New profile" does visible work. The form has a "New profile" heading, pressing the button
  clears the form and moves focus to the first field, and a test covers it.
- A new original brand mark and app icon, keeping the current indigo and gold. The six-petal
  rosette reads as kolovrat-like to the user, so the new mark has no radial or rotational arms.
  It is a "P" monogram whose stem is a lightning stroke.
- Version 0.4.1.

## Done

- [x] Release bundles ship the sidecar with the Agent SDK (no platform packages), the key helper
  and the license files; `cargo xtask bundle-prep` stages them (`tauri.release.conf.json`). The
  macOS `.app` was built locally and its resources checked; the bundled sidecar runs under
  Node.js and resolves the SDK.
- [x] `.github/workflows/release.yml`: macOS (both architectures), Windows (MSI, NSIS, portable
  zip) and Linux (deb, rpm, AppImage); actions pinned by SHA; `contents: write` on the publishing
  job only; release notes from CHANGELOG.md and `SHA256SUMS`; optional macOS signing.
- [x] `cargo xtask notices` generates THIRD_PARTY_NOTICES.md; the gate fails when it is stale.
- [x] Cask, Scoop and winget templates in `packaging/`, filled by `cargo xtask packages`.
- [x] Public README with install steps per OS, the "Not signed yet" note, badges, screenshots in
  both themes and a FAQ; About text and topics in `docs/publishing.md`.
- [x] "New profile" heading, reset and focus, with a test.
- [x] An abstract mark and app icon, without letters: a lightning stroke across an open ring
  (the owner turned down the "P" monogram).
- [x] Version 0.4.1 and its changelog.
