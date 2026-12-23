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
