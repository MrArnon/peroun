---
id: P10-T17
title: "File links in replies"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 8547a4268c7b9f368709495aac761d062d0bf909
feat_commit: 0fd3b60f8e305eb5b85ac2c9c5eb24e3207447e6
---

# P10-T17: File links in replies

Lane K. Spec: Goal 17, Research R11, Section 16, Decisions 38 to 41; P10-S1 E7's record of the
`href` values the Markdown parser hands over. The owner's report (added to the scope): labelled
Markdown links to files and bare `file://` URLs in a reply cannot be clicked. Every name in this
task's tests is synthetic (for example `reports/2026-01-01T0700..2026-01-02T0700.record.md`).

## What the code does today

`MarkdownText.tsx` renders every `a` as an inert span and its path pass skips the inside of links;
`chat/links.ts` refuses any token with a scheme or `//`, so `file://` URLs never link and their
escapes are never decoded; the core's `resolve_path` joins `~/x` to the session's folder and
refuses absolute paths outside that folder. `..` inside a name, several dots and line suffixes
already work in plain text.

## Files

- Modify: `app/ui/src/MarkdownText.tsx`, `app/ui/src/chat/{links.ts,FileLink.tsx}`,
  `app/src-tauri/src/{links,commands}.rs`, `app/src-tauri/src/ipc.rs` (its `resolve_path` only:
  the known folders passed in)
- Tests: new `app/ui/tests/p10-links/**`, `app/src-tauri/tests/chat_links.rs`
- Changelog: `changelog.d/file-links-in-replies.fixed.md`

## Behaviour

- **`parseLinkTarget(href)`** answers `{ path, line } | null`: `null` for a target with any scheme
  but `file:` (web links stay inert, as today), an empty one, or one longer than 4,096 bytes once
  decoded. A `file:` URL: `file:///p`, `file://localhost/p`; on Windows `file:///C:/p` → `C:\p` and
  `file://server/share/p` → `\\server\share\p`; any other host refuses. Percent-escapes are decoded
  once, for URLs and for plain targets alike; an escaped `/`, `\` or NUL refuses the target. A
  plain target (an absolute path, a `~/` or `~\` path, a relative path) is taken as written. A line
  suffix comes off: `:12`, `:12:3`, `#L12`, `#L12-L20`, `#L12C3` (line 12).
- **Markdown links**: the `a` renderer shows a `FileLink` with the link's own children as its text
  when `parseLinkTarget(href)` answers a path; else the inert span, as today. The link's tooltip is
  the decoded path, and its menu is the file link's menu.
- **Bare URLs in text**: `pathTokens` takes a `file://` token (to the next white space, the lead
  and trail rules as today) and gives `FileLink` its decoded path while showing the text as
  written. Plain-text tokens are unchanged, `..` inside names included.
- **The core** (`resolve_path`): a leading `~` followed by `/` or `\` becomes the home folder
  (`peroun_paths`' home; `~user` is never expanded); a relative path resolves inside the session's
  folder as today; an absolute path is normalised lexically (`.` and `..` removed) and kept only
  when it lies lexically under the session's folder or a known folder (Plan 1's list), as given or
  canonical, **before any file system call** (spec, Amendments from the design review, A33); UNC,
  `\\?\` and `\\.\` forms are refused unless a known folder lies on that share; then it is
  canonicalised and checked again inside, and remembered for open and reveal as today. Otherwise it
  answers `None`.
- **Shown** (A34): a link's tooltip and menu give its path; ⌘ or Ctrl with a click on a program, a
  script, an alias or a bundle shows it in its folder instead of opening it; a path outside every
  known folder shows its label (if any), the path in code style and the visible words "(outside
  your folders)".
- The 50 links a message and 1,024 characters a token hold; the first chunk grows by at most 120 B:
  only the test that picks a file target; the parsing and the link live in the lazy
  `chat/targetLink.tsx`.

## Interfaces

```ts
// chat/links.ts
export function parseLinkTarget(href: string, platform?: "mac" | "windows" | "linux"):
  { path: string; line: number | null } | null;
export function pathTokens(text: string): { start: number; end: number; text: string;
  path?: string }[];                                     // path: the decoded form of a URL token
// FileLink takes { text, path?, children? }: children replace the shown text
```

```rust
pub fn resolve_path<'a>(links: &ResolvedPaths, session_cwds: impl IntoIterator<Item = &'a str>,
    known: &[PathBuf], home: Option<&Path>, cwd: &str, path: &str)
    -> Result<Option<String>, String>;                  // commands.rs, this task's new arguments
pub trait PathFs { fn canonicalize(&self, p: &Path) -> std::io::Result<PathBuf>; }   // links.rs
pub fn resolve_inside_with(fs: &dyn PathFs, roots: &[PathBuf], candidate: &str)
    -> Option<PathBuf>;                                // the seam the recording test uses
```

## Tests

UI, `app/ui/tests/p10-links/`: `markdown_links_with_file_targets_open`, `labels_stay_the_link_text`,
`file_urls_in_text_link`, `percent_escapes_are_decoded_once`,
`escaped_separators_refuse_the_target`,
`angle_targets_keep_spaces`, `line_suffixes_are_taken_off`, `names_with_double_dots_link`,
`other_schemes_stay_inert`, `the_link_menu_works_on_target_links`, `outside_paths_stay_text` (the
mocked core answers `null`; the visible note says so), `modified_clicks_reveal_programs`.

Rust, `app/src-tauri/tests/chat_links.rs`, with temporary folders as the known folders and a
temporary home: `tilde_paths_expand_in_the_core`, `absolute_paths_in_any_known_folder_resolve`,
`outside_paths_stay_text` (and a link inside a known folder that points outside),
`remote_paths_touch_no_file_system` (a recording fake: a UNC, a `/net/<host>` and a `file://host/`
path make no file system call), and on the hosted
Windows runner `windows_file_urls_with_drives_and_shares` (the decoded forms resolve and open).

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T17)`.
- [ ] Implementer until green; the first chunk within 120 B; `cargo xtask check`; the hosted
  Windows runner's result; `feat(P10-T17)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **Targets (P9).** The renderer's default address filter empties `file:` and drive-letter targets
  and escapes spaces: pass a `urlTransform` that keeps the parsed target when the file-reference
  test picks it (others keep the default), and decode `%XX` once in `parseLinkTarget`. `[r](/a/b
  c.md)` is no link; `<…>` and `%20` are.
