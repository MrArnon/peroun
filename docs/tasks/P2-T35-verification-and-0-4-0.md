---
id: P2-T35
title: "Verification and 0.4.0"
plan: plan-2c-usability
status: todo
depends_on: [P2-T27, P2-T28, P2-T29, P2-T30, P2-T31, P2-T32, P2-T33, P2-T34, P2-T36, P2-T37]
test_commit: null
feat_commit: null
---

# P2-T35: Verification and 0.4.0

- [ ] Gates: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`.
- [ ] Demo states updated (modes, models, commands, groups, Live removal, links) and screenshots
  in light and dark at 1280×800 and 900×700, reviewed against the spec; findings fixed in one wave.
- [ ] End-to-end probe: no model request before the first prompt; Auto start and fallback.
- [ ] Debug bundle (`cargo tauri build --debug`): notifications and the badge show as Peroun,
  not the terminal.
- [ ] `docs/verification/plan-2c.md`; changelog fragments; version 0.4.0.
