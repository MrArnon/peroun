---
id: P5-T01
title: "Editor"
plan: plan-5-editor
status: planned
depends_on: [P2-T14]
test_commit: null
feat_commit: null
---

# P5-T01: Editor

Placeholder for Plan 5. It is detailed into tasks with the writing-plans skill when Plan 4 ships.

## Scope

Monaco, tree, quick open, search, git status/diff/staged view; generic LSP client; one task per
language in priority order, each with an integration test (diagnostics + go-to-definition on a
sample project); stop when a language stops being cheap.
The editor reuses the Plan 4 code viewer's git change highlighting and opens chat file links at the
line.
