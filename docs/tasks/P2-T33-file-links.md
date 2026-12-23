---
id: P2-T33
title: "File links"
plan: plan-2c-usability
status: in-progress
depends_on: [P2-T24]
test_commit: 8160ffc
feat_commit: null
---

# P2-T33: File links

**Files:** `app/ui/src/chat/links.ts`, `app/ui/src/chat/ToolCard.tsx`, `app/ui/src/chat/DiffView.tsx`,
`app/ui/src/MarkdownText.tsx`, `app/src-tauri/src/commands.rs` (resolve and open a path inside the
session folder), capabilities; Tests: `app/ui/tests/links/*.test.tsx`,
`app/src-tauri/tests/open_path.rs`.

**Behaviour:** paths in tool rows, diff headers and Markdown that resolve inside the session folder
and exist become links; `path:line` keeps the line for later; click opens with the default app; a
secondary action reveals in Finder or Explorer. The Rust command refuses paths outside the session
folder after resolving symlinks and `..`.

**Tests:** `tool_row_path_is_link`, `markdown_path_inside_folder_is_link`,
`outside_and_missing_paths_not_linked`, `path_line_parsed`, Rust `open_refuses_outside_folder`,
`open_resolves_symlinks_before_check`.
