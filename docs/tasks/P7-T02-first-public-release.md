---
id: P7-T02
title: "First public release (0.4.1)"
plan: plan-7-packaging-and-release
status: todo
depends_on: [P2-T35]
test_commit: null
feat_commit: null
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
- Builds are unsigned for now. Signing and notarization switch on when their secrets exist
  (future work).
- THIRD_PARTY_NOTICES.md is generated from the Rust and npm dependency metadata and ships in the
  bundles.

## One-command installs

- macOS: `brew install --cask mrarnon/tap/peroun`, from the user's tap repository.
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
