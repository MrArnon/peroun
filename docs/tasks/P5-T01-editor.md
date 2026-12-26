---
id: P5-T01
title: "Editor"
plan: plan-5-editor
status: done
depends_on: [P2-T14, P5-T19]
test_commit: null
feat_commit: 6a379172d3b83222884f75660b2bbd845c3f210c
---

# P5-T01: Editor

The umbrella for Plan 5. It is done when P5-T19 is.

- Spec (decided under the owner's delegation): `docs/specs/2026-12-27-editor.md`
- Plan, lanes and review focus: `docs/plans/plan-5-editor.md`
- Tasks:
  - [P5-S1](P5-S1-editor-probe.md) Editor probe
  - [P5-T02](P5-T02-interfaces-room-and-slots.md) Interfaces, room and slots
  - [P5-T03](P5-T03-saving-files.md) Saving files
  - [P5-T04](P5-T04-folder-listing-and-search-in-the-core.md) Folder listing and search in the
    core
  - [P5-T05](P5-T05-staged-and-unstaged-changes-in-the-core.md) Staged and unstaged changes in
    the core
  - [P5-T06](P5-T06-language-server-client.md) Language server client
  - [P5-T07](P5-T07-language-features-in-the-core.md) Language features in the core
  - [P5-T08](P5-T08-editor-view.md) Editor view
  - [P5-T09](P5-T09-language-features-in-the-editor.md) Language features in the editor
  - [P5-T10](P5-T10-edit-mode-saving-keys-and-close-guards.md) Edit mode, saving keys and close
    guards
  - [P5-T11](P5-T11-file-tree.md) File tree
  - [P5-T12](P5-T12-quick-open-and-search-in-files.md) Quick open and search in files
  - [P5-T13](P5-T13-staged-and-unstaged-in-the-changes-view.md) Staged and unstaged in the
    Changes view
  - [P5-T14](P5-T14-python.md) Python
  - [P5-T15](P5-T15-html-css-javascript-typescript-and-json.md) HTML, CSS, JavaScript, TypeScript
    and JSON
  - [P5-T16](P5-T16-csharp.md) C#
  - [P5-T17](P5-T17-rust.md) Rust
  - [P5-T18](P5-T18-c-and-cpp.md) C and C++
  - [P5-T19](P5-T19-verification-and-0-8-0.md) Verification and 0.8.0
- Follow-up: [P5-T20](P5-T20-editor-follow-up.md) Plan 5b, planned.

## Scope

As the owner set it: an editor with a file tree, quick open, search, and git status with a staged
diff view; a generic language server client; one task per language in priority order (Python;
HTML, CSS, JavaScript, TypeScript and JSON; C#; Rust; C++; Java; Kotlin; Scala), each with an
integration test (diagnostics and go to definition on a sample project), stopping when a language
stops being cheap; the code viewer's git change highlighting reused; chat file links opened at
the line. The spec records how each part was decided: the heavy editor component of the original
design was measured out for a modular editor library (Decision 2), language servers run only
after per-folder consent (Decision 24), and Java, Kotlin and Scala wait for Plan 5b (Decision 31).
