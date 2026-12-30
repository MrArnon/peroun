---
id: P10-T11
title: "Dropping files on a terminal"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T10]
test_commit: 351e122b54e7f2e045aacce6db5762b59268bf19
feat_commit: c334bd489d9449d5c7be2420883578aaa2c817ae
---

# P10-T11: Dropping files on a terminal

Lane E, after P10-T10. Spec: Goal 6, Research R6, Section 6, Decisions 25 and 26; P10-S1 E7's
ruling. The owner asked that a drop on an open terminal does what a terminal does: insert the path.

## Files

- Modify: `app/ui/src/{TerminalTab.tsx,terminalAttach.ts}`,
  `app/ui/src/workspace/drop/PaneDrop.tsx`,
  `app/src-tauri/src/{pty,shell}.rs` (`PtyInfo.quoting`)
- Create: `app/ui/src/terminalDrop.ts` (in the `terminalAttach` chunk)
- Tests: new `app/ui/tests/p10-terminal-drop/**`, `app/src-tauri/tests/pty_quoting.rs`
- Changelog: `changelog.d/terminal-drop.added.md`

## Behaviour

- **The core** records each pty's quoting when it opens it, by its program's file name
  (`quoting_for(program, os)`, spec, Amendments from the design review, A24): `posix` for `sh`,
  `bash`, `zsh`, `dash`, `ksh`, `mksh`, `ash` on Unix; `fish`; `powershell` for `pwsh` and
  `powershell`; `cmd` for `cmd.exe`; `plain` for anything else (another shell, a Windows `bash.exe`);
  `pty_list` answers it. A pty opened with `Runs::Agent` (a resumed session, a sign-in terminal:
  the agent reads the text, no shell does) is `posix` on Unix and `dquote` on Windows, whatever
  the program's name (spec, A58).
- **Quoting** (`quotePath(path, quoting)`), after A25's refusal of any control, bidirectional or
  format character in the path: `posix` bare when every character is in `A-Za-z0-9._-/+=@%,:`,
  else single quotes with `'` written `'\''`; `fish` single quotes with `\` written `\\` and `'`
  written `\'`; `powershell` always single quotes, each of `'` U+2018 U+2019 U+201A U+201B doubled;
  `cmd` double quotes when the path holds a space or one of
  ``&()[]{}^=;'+,`~``, a trailing backslash
  doubled, and a path holding `"`, `%` or `!` refused; `plain` bare when every character is in the
  safe set, else refused ("This terminal's shell is not one Peroun knows how to quote for");
  `dquote` always double quotes, a path holding `"` refused.
- **A system drop** on a visible terminal (the terminal element under the drop's position, by
  P10-S1 E7's hit test, inside the active panel): the terminal inserts the first
  `TERMINAL_DROP_MAX` paths, quoted and joined by spaces, with a trailing space, through the
  terminal's `paste` (bracketed paste when the shell asked for it), and takes focus; the rest are
  named in a notice ("3 more paths were not inserted"). `PaneDrop` skips its overlay and its open
  over a visible terminal, as it skips message boxes; a hidden terminal takes no drop.
- **A tree drag** onto a terminal: the terminal registers its element with
  `registerTerminalTarget(el, onInsert)` while mounted and visible (P10-T02's registry), so the
  drag shows "Insert path" and its drop inserts that one path, quoted the same way.
- Nothing is read, opened or granted: the paths are text.

## Interfaces

Copied from P10-T02:

```ts
type PtyInfo = { id: string; sessionId: string; exited: number | null; title?: string;
  quoting: "posix" | "fish" | "powershell" | "cmd" | "dquote" | "plain" };
export function registerTerminalTarget(el: HTMLElement, onInsert: (text: string) => void): () => void;
export const TERMINAL_DROP_MAX = 20;                      // releaseLimits.ts
// terminalDrop.ts (this task)
export function quotePath(path: string, quoting: PtyInfo["quoting"]): string | null;
```

```rust
pub enum Runs { Shell, Agent }
pub fn quoting_for(program: &Path, os: Os, runs: Runs) -> Quoting; // pty.rs (P10-T02 stub)
```

## Tests

UI, `app/ui/tests/p10-terminal-drop/`: `drops_insert_quoted_paths` (paths with a space, a `'` and a
name like `2026-01-01T0700..2026-01-02T0700.record.md`), `quoting_per_shell` (each quoting over
the same synthetic paths, among them `x\';rm -rf ~;#` for `fish`, `a’; calc; ’b.txt` for
`powershell`, `%PATH%` and `a!b` for `cmd`, `C:\My Files\a.txt` and `a"b` for `dquote`),
`cmd_refuses_double_quotes`,
`drops_refuse_control_characters` (ESC, `\r`, `\t`, `\x0f`, `\x9b`, U+202E),
`plain_shells_take_safe_paths_only`, `drops_are_capped` (20 and 21 paths),
`a_terminal_drop_opens_nothing` (`viewerOpenDropped` never called), `hidden_terminals_take_no_drop`,
`tree_drags_insert_the_path`.

Rust, `app/src-tauri/tests/pty_quoting.rs`: `the_core_reports_the_quoting` (`quoting_for` over
program
paths built for each system and each shell name above, with `Runs::Shell` and `Runs::Agent`, the
agent's own program among them; no shell is started).

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T11)`.
- [ ] Implementer until green; the first chunk within lane E's 150 B; `cargo xtask check`;
  `feat(P10-T11)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **The hit test (P9).** Drop positions are the page's CSS pixels on macOS and Linux and device
  pixels on Windows: divide by `devicePixelRatio` on Windows only, in `terminalDrop.ts` and in
  `workspace/drop/PaneDrop.tsx` (this lane's file; today's division misplaces pane drops on 2×
  displays). Insert through the terminal object's `paste`, which honours bracketed paste.

## Record

- **Room.** By the gate's encoder the first chunk is 167,637 B, 45 B over the base's 167,592 B,
  inside the 52 B lane E had left. The registry loads apart from the `terminalAttach` chunk, so the
  first chunk does not list it among that chunk's preloads; the chunk is 2,540 B of its 3 KiB.
