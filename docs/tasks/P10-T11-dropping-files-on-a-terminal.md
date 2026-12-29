---
id: P10-T11
title: "Dropping files on a terminal"
plan: plan-10-release-1-1
status: todo
depends_on: [P10-T10]
test_commit: null
feat_commit: null
---

# P10-T11: Dropping files on a terminal

Lane E, after P10-T10. Spec: Goal 6, Research R6, Section 6, Decisions 25 and 26; P10-S1 E7's
ruling. The owner asked that a drop on an open terminal does what a terminal does: insert the path.

## Files

- Modify: `app/ui/src/{TerminalTab.tsx,terminalAttach.ts}`, `app/ui/src/workspace/drop/PaneDrop.tsx`,
  `app/src-tauri/src/{pty,shell}.rs` (`PtyInfo.quoting`)
- Create: `app/ui/src/terminalDrop.ts` (in the `terminalAttach` chunk)
- Tests: new `app/ui/tests/p10-terminal-drop/**`, `app/src-tauri/tests/pty_quoting.rs`
- Changelog: `changelog.d/terminal-drop.added.md`

## Behaviour

- **The core** records each pty's quoting when it opens it: `powershell` for a program whose file
  name is `pwsh.exe` or `powershell.exe` (any case), `cmd` for any other program on Windows, `posix`
  elsewhere; `pty_list` answers it.
- **Quoting** (`quotePath(path, quoting)`): `posix` leaves a path bare when every character is in
  `A-Za-z0-9._-/+=@%,:`, else wraps it in single quotes with each `'` written `'\''`; `powershell`
  the same test, single quotes with each `'` written `''`; `cmd` wraps in double quotes when the path
  holds a space or one of ``&()[]{}^=;!'+,`~``, and refuses a path holding a double quote or a line
  break ("This path cannot be typed into cmd safely"). A line break refuses the path in every
  quoting.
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
  quoting: "posix" | "powershell" | "cmd" };
export function registerTerminalTarget(el: HTMLElement, onInsert: (text: string) => void): () => void;
export const TERMINAL_DROP_MAX = 20;                      // releaseLimits.ts
// terminalDrop.ts (this task)
export function quotePath(path: string, quoting: PtyInfo["quoting"]): string | null;
```

## Tests

UI, `app/ui/tests/p10-terminal-drop/`: `drops_insert_quoted_paths` (paths with a space, a `'` and a
name like `2026-01-01T0700..2026-01-02T0700.record.md`), `quoting_per_shell` (each quoting over
the same synthetic paths), `cmd_refuses_double_quotes`, `drops_are_capped` (20 and 21 paths),
`a_terminal_drop_opens_nothing` (`viewerOpenDropped` never called), `hidden_terminals_take_no_drop`,
`tree_drags_insert_the_path`.

Rust, `app/src-tauri/tests/pty_quoting.rs`: `the_core_reports_the_quoting` (the rule over program
paths built for each system; no shell is started).

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T11)`.
- [ ] Implementer until green; the first chunk within lane E's 150 B; `cargo xtask check`;
  `feat(P10-T11)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
