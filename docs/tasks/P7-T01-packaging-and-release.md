---
id: P7-T01
title: "Packaging and release"
plan: plan-7-packaging-and-release
status: planned
depends_on: [P2-T14]
test_commit: null
feat_commit: null
---

# P7-T01: Packaging and release

Placeholder for Plan 7. It is detailed into tasks with the writing-plans skill when Plan 6 ships.

## Scope

per-OS bundles, signing (needs certificates), release workflow (release PR →
tag → build → signed checksums).

## Carried from Plan 1

- Generate THIRD_PARTY_NOTICES from cargo metadata and the npm scan (MPL-2.0 source
  statement), with a gate step that checks it is current.
- Replace the template's Tauri/Vite logos, icons and favicon.
- Scrub internal references from docs; pin Docker base images by digest.
- Windows: kill terminal process trees with a Job Object (needs an ADR for the FFI crate).
Bundles carry Peroun's bundle identifier so notifications and the badge show Peroun's name and
icon (unbundled development runs show the terminal instead).

## One-command install (user request)

- macOS: Homebrew cask, first in a Peroun tap (`brew install --cask <owner>/tap/peroun`), then
  homebrew/cask once notable (`brew install --cask peroun`). Needs Developer ID signing and
  notarization; Homebrew drops casks that fail Gatekeeper.
- Windows: winget manifest in microsoft/winget-pkgs (`winget install Peroun.Peroun`); a Scoop
  bucket as a second channel. Code signing to avoid SmartScreen warnings.
- Linux: `.deb`, `.rpm` and AppImage on GitHub Releases; an apt repository and Flathub later; no
  `curl | sh` installer.
- Updates through the package managers; an in-app updater only if the user allows its network
  call.
- Building from source stays in the README as the alternative.

## Public README, description and badges (user request)

- No explanation of the name. One short non-affiliation line stays at the bottom, needed only for
  the one factual mention of the supported agent CLI under "Prerequisites".
- Public text never uses brand or product names, because Peroun is for any AI model or agent from
  any provider. The single exception is that one line under "Prerequisites".
- A plain, human description without emojis: a light, fast desktop app for running many AI agent
  and model sessions side by side; written in Rust; every session from every project in one
  window, searchable and resumable; each session optionally in its own git worktree; Peroun tells
  the user when a session needs them; local first, no telemetry; macOS, Windows and Linux.
- Findability: a GitHub About line under 350 characters, topics (`ai`, `ai-agents`, `llm`,
  `agents`, `multi-agent`, `ai-tools`, `rust`, `desktop-app`, `developer-tools`, `productivity`,
  `cross-platform`, `local-first`, `session-manager`, `git-worktree`), clear headings, a short
  feature list, screenshots in both themes and a short FAQ.
- Badges from shields.io: build status, latest release, license, platforms, Rust, and downloads
  once releases exist.
- The README lists only features that have shipped.
