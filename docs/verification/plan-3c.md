# Plan 3c verification (0.6.0 composer and sessions)

- Date: 2026-12-25
- Machine: macOS 26.7.3, Apple silicon; agent CLI 2.1.358 for the end-to-end checks, in a
  temporary config folder against a local fake model service; demo build in Playwright Chromium
  for the scene check
- Commit range: the 0.5.1 release commit (`271059e7dd5512199ebdf5f1da26a3a8f5b13eae`) through
  the 0.6.0 release commit on `main`; the plan's work starts at
  `37265089db885db11046f0b988fbb5d1503041c4`
- Plan: [plan-3c-composer-and-sessions.md](../plans/plan-3c-composer-and-sessions.md); spec:
  [composer and sessions](../specs/2026-12-25-composer-and-sessions.md); tasks P3-S2 and P3-T19
  to P3-T38
- The browser demo with Playwright is used for the visual check, as for 0.5.1 (spec decision 28).
  Screenshots stay outside the repository.

## Features

The four groups the owner chose after 0.5.1, each with the tasks that build it.

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Images, files and mentions | P3-T20, P3-T23, P3-T25, P3-T28, P3-T29 | Attach by drop, paste or the attach dialog; image chips with a preview; `@` mentions from a git-aware file list |
| Queue and rewind | P3-T21, P3-T24, P3-T31, P3-T32, P3-T36 | Messages queue while the agent works; rewind files to before a message, fork from it, or both, after a native confirmation |
| Change review | P3-T22, P3-T26, P3-T33, P3-T34, P3-T36 | A Changes tab with diffs against the last commit and visible hidden characters; a tasks strip and panel for background commands and subagents |
| Sessions and keys | P3-T27, P3-T30, P3-T35, P3-T37 | Rename, pin, archive and unread marks with a filter; the shell terminal tab; Shift+Tab mode cycling; session keys and reopened tabs |

P3-T19 added every interface as types, stubs and slots before the nine lanes started.

## Tasks

| Task | Feature commit | Review fixes |
| --- | --- | --- |
| P3-S2 Composer probe | `f2b41b9d032ba6f5b64825d11186e8660bcca034` | none |
| P3-T19 Interfaces and slots | `440594a3237e68c5deb45a550a41bb2d99e07297` | 3, among them the crate-root exports `068d6bf4f75da92093f7a1ad3be7192b1bc28306` |
| P3-T20 Images and message ids in prompts | `e228b9dd9cb885fe96100e2d2a2e6e8ffa462103` | none |
| P3-T21 Checkpoints, rewind and fork in the sidecar | `6b15c2b616af055b3a563429d3e7c32660ef3b28` | none |
| P3-T22 Task events, stop and background | `29a9f505f62e262e093f4f438cc506dc12ee8412` | none |
| P3-T23 Attachments in the core | `bde3b421ca779d96e96f8e181c38b23d68b19b32` | none |
| P3-T24 Rewind, fork and task commands | `78f844a11e9c43b4969a54242dcb6b388b651e4b` | none |
| P3-T25 Git-aware file list | `42a40042cc8e171167ef9641ada160812be2f197` | 1 |
| P3-T26 Working-tree changes | `37ec3782d6a4ffad31a972a9558dd0a98c707ab0` | 3 |
| P3-T27 Shell terminal | `86f5a6c67b8e43f37097f43d59424455053b2d8e` | none |
| P3-T28 Attachments in the message box | `80363120e21adc32dfe40cb6173be2b4f9d84975` | 3 |
| P3-T29 Mention picker | `4e9638b23e76d2e8c972d1a035e0761b9e2aea41` | none |
| P3-T30 Shift+Tab cycles the mode | `c747fced4ce70ddca1b2c32281f5ff12c573dcf3` | 2 |
| P3-T31 Queued messages | `493c7b2e270dc3c876d83c67223b61bac447550e` | 2 |
| P3-T32 Rewind and fork from a message | `bbf26e2c776fc1d2bf50cef0aa16f377abaf8c77` | 2 |
| P3-T33 Tasks panel | `79e99ab212eb5ee7c72205d3816c11d2596a9561` | 5 |
| P3-T34 Changes view | `bcb050c7e28dbad4e877abdbe46f831b822c5f39` | 1 |
| P3-T35 Session marks and filter | `42270396bc32cd53a8438dc157c390946722f174` | 3 |
| P3-T36 Changes, terminal and fork tabs | `c194f9590a3a378a18e9874ae070dbe64eabb7b7`, then `ab85da2b515c5336fb4bcacd7b0ff10f2b7e59f1` | 4 |
| P3-T37 Keys, reopened tabs and session names | `9148ba19cd776c6528d8a407371ab49f051f54b2` | 3 |
| P3-T38 Verification and 0.6.0 | this record to the release commit | the budget step, the end-to-end lane, the final fix wave, the browser check fixes, the Minors lane, the flaky alert fix and the coverage lane below |

Every lane merged into `lane/p3c-int`; all of them were in at
`18b16867b60247ba9fcf97ec8d064465e1a57439`. Controller rulings on frozen tests kept every
assertion: three earlier chat tests gained the new prompt arguments
(`45c31a95d4451f9e26170985dd101690683eb1a0`), and the P3-T25, P3-T28, P3-T33, P3-T36 and P3-T37
harness faults were fixed without changing what they check.

## End to end

`app/src-tauri/tests/e2e_composer.rs`, every test ignored, run on the lane commit
`4473b04d44b5397dbd3dca5ef16372c55b9aa07a` on macOS with agent CLI 2.1.358:
`npm run --workspace sidecar build && cargo build -p peroun-secrets && cargo nextest run -p peroun
--run-ignored only --test e2e_composer`. 9 run, 9 passed, about 14 s.

Each test had its own scratch with `config/`, `home/`, `tmp/` (`CLAUDE_CONFIG_DIR`, `HOME`,
`TMPDIR`, `CLAUDE_CODE_TMPDIR`) and `repo/`, refused when it lay inside the real home or agent
config; a gateway profile on the fake model service at 127.0.0.1 with an obviously fake key; and a
refusing proxy in `HTTPS_PROXY` and `HTTP_PROXY`, with `NO_PROXY=127.0.0.1,localhost`. Every test
made 0 proxy attempts, and the fake service saw only `POST /v1/messages`. No model was called, and
no folder of a scratch was left in the shared temporary folder.

| Test | Result | Evidence |
| --- | --- | --- |
| `image_reaches_the_model_request` | Pass | A synthetic 64×48 PNG (about 9 KB); prompt blocks `[text, image, text, text]`, the image before the prompt's text; `image/png`, base64 length 12444 and SHA-256 equal; the agent's image copy only under the scratch's `tmp/` |
| `mention_text_reaches_the_request` | Pass | The request text holds `@notes/mention-target.md` and `@"dir with space/gamma.txt"`; separate blocks hold both files' content |
| `queued_message_runs_after_the_turn` | Pass | Running during a 3 s turn, ready after its turn end; the held message then sent, its request after the first's and holding the first answer; 2 turn ends |
| `rewind_restores_a_scripted_edit` | Pass | A scripted Write of `alpha.txt` and Edit of `README.md`; a refusing consent answers Cancelled, listed `[README.md, alpha.txt]` (+1 −2) and left the files alone; a granting one answers Rewound `[alpha.txt, README.md]`: `alpha.txt` gone, `README.md` as committed |
| `fork_resumes_before_the_message` | Pass | Fork at message 2: a new session id; its first request holds message 1 and the new text, not message 2 |
| `background_task_is_stopped` | Pass | A scripted `sleep 30` in the background: a shell task, backgrounded; after `stop_task` the statuses running, killed, stopped |
| `changes_list_and_diff_for_a_scratch_repo` | Pass | After the agent's Edit and Write: `README.md` modified +1 −1, `notes/new.md` untracked, `build/` not listed and named ignored when asked; the diff `- line two` / `+ line two changed`; an unknown folder refused |
| `git_aware_file_list` | Pass | 7 entries through git; the agent's new file listed; `build/` and `*.log` left out; `@agent` ranks `notes/agent-made.md` first; the second read from the cache |
| `shell_terminal_starts_in_the_folder` | Pass | "Terminal — repo" with `/bin/sh`; `pwd` printed the scratch repository, `$HOME` the scratch home; an unknown folder refused |

The Plan 3 checks still pass beside them: `--test e2e_extensions`, 11 run, 11 passed, 17 s.

The run found one core bug, fixed in `f0b1c986dff648dab4899a0e56310f023853abf4`: the rewound
answer carried the agent's absolute canonical paths while the consent dialog showed paths relative
to the session folder (CLI 2.1.358 names the files in the real run too; the probe saw none). Both
now take the dialog's form; `app/src-tauri/tests/agent_rewind_paths.rs` covers it with a new
`FAKE_REWIND=named` mode of the fake sidecar.

## Probe facts

P3-S2 ran the installed agent CLI 2.1.358 against the fake model service in a temporary config
folder before any lane started ([spike S5](../spikes/s5-composer-probe.md)). Its rulings, in short,
and where they went:

1. Images: Peroun's limits stand (PNG, JPEG, GIF, WebP; 5 MB and 8000 px a side; 10 a message;
   40 MB waiting). The agent re-encodes large images itself (JPEG above about 400 KB, at most
   2000 px a side and about 3.7 megapixels), sniffs the type from the bytes and drops an image it
   cannot decode with a text note. It keeps image data in its transcript and writes a copy to its
   temporary folder, so every probe and end-to-end run sets `CLAUDE_CODE_TMPDIR` in its scratch.
2. Message ids: the agent keeps any string as the id and silently drops a message whose id it has
   seen, also after a resume. So every send, retry, queued edit and fork draft gets a new
   lowercase v4 UUID, and the core refuses a reuse in a live session.
3. Rewind: checkpoints survive a restart, so the actions work after "Restart the session" too. A
   dry run with no files shows "No files changed since this message." and asks nothing; a dry run
   lists files created after the message, which the rewind deletes; paths come absolute and
   canonical and are shown relative to the canonical session folder.
4. Fork: the fork point is the entry just before the user message; forking the first message
   starts a fresh session; a fork has new ids and no checkpoints, so inherited messages have no
   message actions.
5. Queue: a message pushed mid-turn is folded into the running turn and gets no checkpoint, which
   confirms the queue in Peroun (decision 1).
6. Mentions: `@path`, and `@"path"` for a path with whitespace, the only quoting the agent
   resolves; relative, `./` and absolute paths and folders work, also one per line after a blank
   line.
7. Tasks: the kind comes from the task type (shell command or subagent); a stopped task reports
   `killed`, then `stopped`. A foreground command is reported about 3 s after it starts and only
   then can be moved to the background, by its tool use id. After a background task ends the
   agent runs a turn by itself, which the core now counts as running until its end.

## Bundle

Measured as the plan cap was set: `cd app/ui && npx vite build`, then `gzip.compress(data, 9)`
in `python3` on each built file, at `54c983b7a1d81b628297068d01e049e136bac0cd`. The plan allows
4.2 KiB of initial growth over the 165.4 KiB that P3-T19 left, so at most 173670 B. The hard gate
is the bundle step of `cargo xtask check`, 170 KiB by its own deflate measure.

| Part | Budget | 0.5.1 | 0.6.0 |
| --- | --- | --- | --- |
| Initial JavaScript | 170 KiB, plan cap 173670 B | 165.3 KiB | 173620 B (169.6 KiB), 50 B under the cap; 169.8 KB by the gate before the 6 B focus fix |
| Initial CSS | 20 KiB | 7.8 KiB | 8872 B (8.7 KiB) |
| `ChangesView` | 16 KiB | new | 2976 B, plus 847 B CSS |
| `TasksPanel` | 6 KiB | new | 1970 B |
| `ImagePreview` | 3 KiB | new | 496 B |
| `SessionMenu` | 4 KiB | new | 1806 B |
| `ExtensionsView` | 30 KiB | 19.1 KiB | 19533 B, plus 2413 B CSS |

The initial chunk went 177289 B (all lanes merged), 173472 B (the budget step below), 173609 B
(fix wave U), 173614 B (the visual check, 0 B, and the Minors lane), 173620 B (the 6 B focus fix
for the flaky alert test). The gate passed in the full check at
`f424c2d4243f69d0f5196cdc20c29ca4c8e956fd`; it read 169.8 KB before the 6 B fix. The built
`index.html` loads only the initial script and stylesheet and preloads no lazy chunk.

The merged lanes came to 177289 B, over both the cap and the gate, so a budget step moved code out
of the first chunk without changing behaviour, to 173472 B, 198 B under the cap:

| Commit | Change | New lazy chunk |
| --- | --- | --- |
| `631096ce49619898ca7df9d7611714703beef870` | The new session dialog loads on first open | `NewSessionDialog`, 2251 B |
| `f6bf34f2a43a4b8f807a5aa0b7da66f592cd4f01` | The profile form loads on first open | `ProfileForm`, 2160 B; the field part both forms share became a chunk of its own, 298 B |
| `2719f6628184acac0b41fa0d0381a6cd802c0bcb` | The transcript view loads on first open | `TranscriptView`, 1013 B |
| `1926ac518fc66cb1910b30853cda1894b4e1ec83` | Only first-paint glyphs stay; the paperclip moves to the lazy attaching chunk | none |

Their budgets are in `app/ui/lazy-chunks.d/`: `NewSessionDialog` and `ProfileForm` 3 KiB each,
`TranscriptView` 2 KiB. Fix wave U added three more chunks with budgets there: `attaching`
(1556 B of 3 KiB, now loaded on first use, `7317d50edeca82c62d406b4c43f14266d52c803a`),
`dropping` (1404 B of 2 KiB) and `terminalAttach` (697 B of 2 KiB). The gate fails when that
folder is missing (`f5db108a1117870319d060974cd919d3d2e74e4b`). Two small chunks without a
budget load on first use: `sessionMeta` (683 B) and `closedTabs` (643 B); the shared field part
is 284 B.
The demo is not part of the build: its page, `demo.html`, is no build input, and no demo module
or fixture string is in the built files.

## Demo scenes

Fifteen new states in `app/ui/src/demo/composer.ts`, driven to their state by
`composerSteps.ts` on fake data only, each reachable as `demo.html?state=<id>` and checked in
`app/ui/tests/demo/manager-scenes.test.tsx` by its key element's role and name. The fake host
(`fakeComposer.ts`) answers the new commands: attach, mention list, mode, prompt, rewind, fork,
changes, diff and shell.

| State | Key element | Shows |
| --- | --- | --- |
| `attachments` | List "Attachments" | Two image chips, a folder chip, a file chip with a long name, the refusal "This file name cannot be attached." and the drop outline |
| `image-preview` | Dialog "Image preview" | A 1600×900 image with its name, size and pixel size |
| `mention-picker` | Listbox "Files and folders" | Folders and files of the session's folder, and "More match; keep typing." |
| `mode-cycle` | Button "Mode: Plan" | Shift+Tab moved the mode from Auto to Plan; "Mode: Plan" announced |
| `queue` | Text box "Queued message" | Three queued messages, the second being edited, while the agent works; beside it a paused queue with Send next and Clear |
| `message-actions` | Menu "Message actions" | A sent message with image thumbnails and file chips, its three actions enabled |
| `message-actions-running` | Menu item "Rewind files to here", described "Stop the agent first" | The same menu in a running session |
| `rewind` | Log "Messages" | The notice after a rewind: "Files rewound: 4 files 1 file was left as it is." The dialog itself is native |
| `tasks` | List "Tasks" | The strip and the open panel: a running shell command, a running subagent with tokens and tool uses, a finished task and a failed one with a long summary |
| `changes` | Region "Changes" | Modified, added, renamed and untracked binary files, an ignored file, a file outside the folder, word marks and visible U+202E, U+202C and U+200B marks |
| `session-marks` | Menu "Session" | The Pinned group with a renamed session, unread rows and the row menu |
| `session-filter` | Menu item "Archived", checked | The archived sessions shown, with the filter menu open |
| `rename-dialog` | Dialog "Rename session" | The rename dialog with the session's name |
| `terminal-tab` | Tab "Terminal — granite" | The shell terminal tab with a fake prompt and output |
| `fork-tab` | Tab "prism", selected | A fork in a new tab beside its source, with the message in its box |

The scene test passes 33 of 33 (18 earlier and 15 new scenes), and every new state loaded in
Chromium at 1280×800 with no console error and no page scroll.

## Browser checks

On the demo dev server, in Playwright Chromium, from `lane/p3c-int` after fix wave U
(`77e8e450057270dd56a62986f0e9b55aee8bf33e`); the fixes are
`4c96e4a9083e755d78e5e34d36992ee2a64b06de`, merged at
`9effe22a8b4e8ba8b8ec17a76884594d4e5348aa`. One measuring function in the page checked
each state: no page scroll, `.app` fills the window, no element past its box, no text cut without
an ellipsis, and menus, dialogs and listboxes inside the window and not clipped by a scroller.

- The 15 new scenes plus `chat`, `live`, `attention` and `settings`, in light and dark, at
  1280×800, 900×700 and 1280×1200: 114 states.
- The earlier scenes again, in light at 1280×800 and dark at 900×700: `available-long`,
  `available-filter`, `available-details`, `actions-menu-last-row`, `mcp-actions-menu`,
  `long-text`, `notifications`, `plugins`, `install-menu`, `marketplaces`, `mcp-servers`,
  `mode-menu`, `groups`, `empty` and `model-menu`: 30 states.

144 measurements: 132 passed before the fixes, 139 after. The 5 left are no defects: in three
`tasks` states a running task's spinning icon reads 0.7 px past its row while it turns, and in
`model-menu` the model popup reaches 8 to 10 px past the message box, inside its pane and the
window, as in 0.5.1. Every other state passed in both themes at every size. No load logged a
console error, and a fresh load of `chat` requested no `ChangesView`, `TasksPanel` or
`ImagePreview` module, only the initial session menu slot.

| Finding | Scenes | Fix in `4c96e4a9083e755d78e5e34d36992ee2a64b06de` |
| --- | --- | --- |
| A running subagent row squeezed its description to 5 px, one letter per line | `tasks` at 900×700, both themes | The description takes `flex: 1 1 16ch`; the meta line wraps instead |
| The whole mention list scrolled, so "More match; keep typing." sat below the fold | `mention-picker`, all six | The list is a flex column; only its listbox scrolls; the line stays |
| The queue's, the tasks strip's and the Changes view's buttons kept the browser's own look | `queue`, `tasks`, `changes`, by eye | They take the toolbar button rule, its hover and a disabled rule |
| In a split pane the queue's edit box was about 72 px wide | `queue` at 900×700 | The row wraps; the box takes `flex: 1 1 16ch` |
| A black frame around the terminal's rows, worse in light | `terminal-tab`, by eye | The terminal viewport's background is transparent, above the terminal library's own rule |

`app/ui/tests/layout/p3c-visual-css.test.ts` holds a CSS-contract test for each, red before and
green after; tokens only, and 0 B of initial JavaScript. A long file chip in `message-actions`
(dark, 1280×800) looked cut but ends inside its bubble; the open menu covers it. After the fixes,
the UI tests passed, 877 in 213 files, with `tsc --noEmit` and `cargo xtask check --fast` clean.

Shots, in `/tmp/peroun-briefs/p3c-shots/` (outside the repository), as `before-` and `final-`
`<scene>-<theme>-<size>.png`: `tasks` (light 900×700), `queue` (dark 900×700), `mention-picker`
(light 1280×800), `changes` (dark 1280×800), `terminal-tab` (dark before, light after, 1280×800),
`attachments`, `message-actions`, `session-marks`, `image-preview` and `session-filter`.

## Final review

Three reviews of `37265089db885db11046f0b988fbb5d1503041c4..18b16867b60247ba9fcf97ec8d064465e1a57439`,
one each for the Rust core, the sidecar and the UI, then an adversarial pass that tried to refute
each finding.

| Area | Finding | Verdict |
| --- | --- | --- |
| Core and sidecar | A message whose images come to more than about 12 MB in total passes the 16 MiB line limit to the sidecar, never reaches the agent, and loses its attachments | Real; fixed in `c456a6e2acce982c9b4ca82dfc1cd642465808b9` (wave R) |
| Core | A file name or folder layout can turn an attached file's mention into a read of another file | Real, security; fixed in `55ca06636b163346c09c30d79eb5cbca569d65c2` and `5d60851221c4782d19f1acbb04acff0426543c1f` |
| Sidecar | Fork fails in a restarted session until a new turn runs | Refuted |
| Sidecar | The rewind dialog undercounts files when a dry run lists more than 200 | Minor; fixed in `09b75ce77cd0b16d51f2476324a55880730da8ea` |
| UI | Initial JavaScript over the 170 KiB gate | Fixed by the budget step |
| UI | A Changes tab is orphaned by Restart session | Important; fixed in `49037f05282c0f08635356f0f443a05eb18bf991` |
| UI | Queued messages with attachments fail after a restart | Important; fixed in `e063018443a920fe3d59d47a423b19e7893718e0` |
| UI | The Changes view does not refresh when its tab becomes visible | Important; fixed in `bc7ffb66b0cb2852ed4c4fd5f312f35eac0793da` |
| UI | The message actions button drops keyboard focus on every action | Important; fixed in `b082d9765e996271c55fd10c11a7bcae52ffe996` |
| UI | The diff's visible marks miss invisible characters outside the bidirectional set | Important; fixed in `7bfe2553586bc88939f57947a2e1168f03c6a269` |
| UI | The `attaching` chunk loads at mount with no budget; ⌘L can focus a request card's field | Minor; fixed in `7317d50edeca82c62d406b4c43f14266d52c803a` and `f199faa3ce52e63cb9b2f29523d458aafaea86fe` |

The fix wave, in two lanes from `lane/p3c-int`:

- **R, core and sidecar:** cap the raw image bytes of one message (about 11 MiB) before the
  attachments are taken, and give them back on any failure; refuse mention paths holding `"`,
  write `./` before paths that start with `~`, `@` or `-`, and refuse names that are not UTF-8;
  make a rewind exclusive while its dialog is open; fail closed when the ignore check returns too
  few records; attach non-regular files without opening them; return git failures instead of
  walking the folder; fail the gate when the lazy budget folder is missing; and, where small, the
  sidecar's Minors (the count past 200 files, task ids kept opaque, rewind paths passed on
  uncleaned).
- **U, UI:** the five Important UI findings, picker rows for `"` entries, and small Minors.

Results:

- **R**: 13 commits, `c456a6e2acce982c9b4ca82dfc1cd642465808b9` to
  `8064e955080659dd7ab7673129d3ac841210f1ac`, merged at
  `bb162df62cde8884bde5cfc861e53d744dc30e4e`. Everything above, plus a bound on waiting
  attachments: they are taken only for an open session, a preview goes to the caller once and is
  not kept, and images waiting in all sessions together stop at 160 MB. The sidecar answers an
  oversized request line with an error carrying its id, and both sides now require a tool use id
  to move a task to the background. Its gates passed except `windows-check`, where two test lints
  that only Windows sees failed; `b57c31bdd778ea9592287585ab7614f05bfd23df` quiets them.
- **U**: 22 commits, `49037f05282c0f08635356f0f443a05eb18bf991` to
  `5d60851221c4782d19f1acbb04acff0426543c1f`, merged at
  `77e8e450057270dd56a62986f0e9b55aee8bf33e`: the five Important findings, the two UI Minors in
  the table, the picker leaving out quoted, control and bidirectional names, seven of the ten
  earlier UI Minors and part of two more (see [Follow-ups](#follow-ups) for what is left). UI
  tests 857; initial JavaScript 173609 B.
- Controller fixes on the integration branch: the lazy budget list test names the three new
  chunks (`d25fa694061c86524113f481ed4f64ce03498bbd`), the end-to-end consent match ignores the
  new total (`dc03c2cd1b3a3226585427b8d170cb62a8ed068f`), and the flaky alert test in the server
  flow waits for the alert and its focus (`ea7018960c8fb9ce1b140c0d583ca8a2cdb15c7b`, assertions
  unchanged). Its cause, the alert taking focus in an effect that raced a click, is fixed in
  `0f6eba0d30baa244aedc5eb740f8d41df80df3ae` with a test in
  `b9237bdc66c139fb646731a3117cd24d2b91cdf8`.

A re-review of the fix wave: the core was not ready only because the lazy budget list test did
not name the new chunks (fixed in `d25fa694061c86524113f481ed4f64ce03498bbd`); the sidecar and
the UI were ready. It raised nine Minors, which a Minors lane took (merged at
`75ea25f210ce9b020948d68bd5601da22e53b976`):

| Minor | Commit |
| --- | --- |
| A send that failed because its session closed put attachments back under a new entry | `932f96bc5b4c9289fb45deef4a2409cbeefb5872` |
| The limit across sessions refused with "in this session" when this session held nothing | `7f11007f519ced5fa6cd03a5ce63348ab308405c`, by first dropping what waits for closed sessions |
| A comment sat on the wrong function | `2b86a66ef07a57a3df63f7c07f36240b8fd2dc6d` |
| A dry run whose only files cannot be listed read as nothing to rewind | `f02a1a36904ba2302ff25c63a8e87833a7513bde` |
| The sidecar's image cap left no room for each image's base64 padding | `002822563c6592dc7f5408ceedbd20f0ffc41329` |
| The mention picker let through names the core refuses | `b0ab85822eb52e75a306a5cd70debd815dd38e99` |
| Queued attachments dropped on a restart stayed held in the core | `6208f810488707ed0ba9007250b033015990a731`, in the core when the agent closes |
| Focus sits on the page while a message action is busy | Left: a frozen test asserts the button is disabled |
| A repeated mode refusal left the asked mode stale | `3217d4519164cb80ae70eb1584fecc39e7e5e201` |

## Gates

Run on `lane/p3c-int` at `f424c2d4243f69d0f5196cdc20c29ca4c8e956fd`, after every lane, the fix
wave, the visual check, the Minors and the coverage lane had merged.
`54c983b7a1d81b628297068d01e049e136bac0cd` after it only marks two tests as skipped on Windows.

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | Pass: 884 tests; `app/src-tauri` line coverage 84.8% (81.4% before the coverage lane) |
| `cargo xtask linux` (Debian bookworm container) | Pass: 882 tests |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | Pass |
| CI (GitHub Actions) on macOS, Windows and Linux | `ci/p3c-int-f424c2d`: macOS and Linux pass; Windows fails on the two new portable terminal exit tests, whose line program never exits under the hosted runner's pseudo console. `54c983b7a1d81b628297068d01e049e136bac0cd` skips those two on Windows. The rerun on `ci/p3c-int-54c983b` passes on macOS, Windows and Linux. |
| Release workflow publishes "Peroun 0.6.0" | Pending: after the tag |
| Bundle on the release candidate | Pass: 173620 B initial at `54c983b7a1d81b628297068d01e049e136bac0cd`, 50 B under the plan cap; 169.8 KB by the gate's measure (see [Bundle](#bundle)) |
| Product-name sweep of `app/ui/src`, `sidecar/src` and `app/src-tauri/src` | Pass: brand words appear only in code identifiers |
| `cargo xtask check --fast`, the demo scene test and `tsc --noEmit` on this record's lane | Pass on `lane/p3c-docs` from `a85d6c143ba99d65f76588e613d4267595efd148` with the draft; scene test 33 of 33. `cargo xtask check --fast` passes again on `lane/p3c-int` with this record |

Earlier, at `d25fa694061c86524113f481ed4f64ce03498bbd`, the local gates passed (848 tests on
macOS, 846 on Linux) while CI failed twice: the flaky alert test on macOS, fixed as above, and
`app/src-tauri` coverage on Windows, 79.0% under the 80% floor. The coverage lane
(`f424c2d4243f69d0f5196cdc20c29ca4c8e956fd`) adds tests that run on every system: the terminal
hub through a small line program (`935e27ad64451f282bc092fbf65efe27a28f6b86`), a Windows variant
of the stubborn sidecar shutdown test (`e1097702ed02399b3c5567d925e79b1de41883b4`), and the core
commands, file walks, changes and attachments.

## Manual checks added

A "Composer and sessions (0.6.0)" list for
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), in that file's form, for macOS,
Windows and Linux; the steps for the five that matter most are under
[Open: maintainer](#open-maintainer).

Composer and sessions (0.6.0), on macOS, Windows and Linux, in a release build:

- [ ] Drop a file and an image from the system's file manager onto a message box, and onto the
  second pane's: only the box under the pointer shows the outline and gets the chips. Paste a
  screenshot.
- [ ] Rewind a real edit: the dialog lists the files, Cancel is the default, Escape cancels, and
  Rewind restores the files.
- [ ] Fork from a message and send the edited message in the new tab; a message sent while the
  agent works is queued and goes after the turn.
- [ ] The shell terminal opens in the session's folder, without the nested-session variables;
  `exit` shows that the process exited, on Windows too (see the
  [manual Windows terminal check](../tasks/P7-T04-manual-windows-terminal-check.md)).
- [ ] ⌃Tab or Ctrl+Tab, ⌘⇧T or Ctrl+Shift+T, ⌘L or Ctrl+L, and ⌃\` or Ctrl+\`, with focus in a
  chat and in a terminal.
- [ ] Shift+Tab with the setting on and off, and with VoiceOver, Narrator or Orca running.
- [ ] The Changes view in a real repository: the list, a diff, Refresh, and the tab after
  Restart session.
- [ ] Rename and pin a session, then restart Peroun: the name and the pin stay.

## Known limits

- The queue lives in the window's memory: a reload loses queued messages. Image previews last
  while the window lives; after a reload a sent message shows its image names only.
- Rewind and fork need an open, idle session with file checkpoints on. A setting the user's
  organisation manages can turn checkpoints off, and rewind then says so. Messages a fork
  inherited have no message actions, since the agent gives them new ids and the fork has no
  checkpoints.
- The Changes view compares with the last commit, not with the session's start, so changes made
  before the session show too, and a commit the agent made hides its changes.
- Session marks live in this machine's web view storage: they do not follow the user to another
  machine, and clearing the web view's data drops them.
- Images waiting to be sent are limited to 11 MB a message, 40 MB a session and 160 MB across
  sessions; what a session holds is dropped when its agent closes.
- The initial chunk is 50 B under the plan's cap; the next feature in it needs room made first.
- In a session that uses a connection profile, the sidecar drops the user's own
  `CLAUDE_CODE_TMPDIR` with the other agent variables, so the agent's image copies go to its
  default temporary folder.
- The two portable terminal hub tests that check a program's exit and exit code are skipped on
  Windows; exit codes there rest on the terminal crate's own tests and a manual check.

## Follow-ups

One line each, from the reviews, the lanes and the gates.

- A refused mode is still announced when Shift+Tab asks for it (UI review, the rest of Minor 1).
- Focus falls to the page when a task's Stop button goes away (UI review, the rest of Minor 5).
- A paste that holds both text and an image keeps only the image (UI review, Minor 6).
- Keep the message actions button focusable while an action is busy, with `aria-disabled` and a
  guard; a frozen test asserts it is disabled, so a Plan 4 task changes that contract.
- Plan 4: move the frozen tests' synchronous queries to `findBy*`, so the message actions menu,
  the queue's edit row, the mention picker and the new Settings sections can load lazily.
- Let the sidecar pass the user's own `CLAUDE_CODE_TMPDIR` through in profile sessions.
- Make the core's prompt builder, `prompt_input`, reachable from tests, so the end-to-end mention
  test stops copying its format.
- Filter or remove the `PEROUN-E2E-*` groups in the owner's sidebar, left by Plan 2 end-to-end
  runs that used the real agent config.
- Cap the size of the `cargo xtask linux` cache volumes, which grow with every run.
- In a very narrow split pane the queue's Cancel wraps alone onto its own line.
- Replace the raw px values in `tasks.css` and `chat-extras.css` with tokens.
- Confirm on the production build in the app that a fresh start requests none of the lazy chunks;
  the browser check saw it only on the dev server.
- `RemoveConfirm` takes focus in a `useEffect`, the pattern that made the scopes alert test
  flaky; move it to `useLayoutEffect`.
- Run the two portable terminal exit tests on Windows again once their line program exits there,
  and do the [manual Windows terminal check](../tasks/P7-T04-manual-windows-terminal-check.md)
  meanwhile.
- Plan 4: let each lane own a small exports file in the core, since the frozen crate root hid
  missing exports until the integration branch ran clippy on all targets.

## Open: maintainer

None of these has been done; each needs a person at a real desktop with a release build of 0.6.0.
They use the real agent and its model, in a scratch repository.

1. **The native rewind dialog**, on each system. Make a scratch repository:

   ```sh
   mkdir -p ~/peroun-rewind && cd ~/peroun-rewind && git init -q && echo one > a.txt && git add a.txt && git commit -qm start
   ```

   ```powershell
   New-Item -ItemType Directory -Force "$HOME\peroun-rewind" | Out-Null; Set-Location "$HOME\peroun-rewind"; git init -q; Set-Content a.txt one; git add a.txt; git commit -qm start
   ```

   Start a session there and send "Write two into a.txt and create b.txt with three". When the
   turn ends, point at the message, open Message actions and pick Rewind files to here. The
   dialog reads "Rewind files?", lists `a.txt` and `b.txt` with the line counts, and says files
   created after the message are deleted. Press Escape: nothing changes. Pick it again and press
   Enter: Cancel is the default, nothing changes. Pick it a third time and choose Rewind: the
   chat says "Files rewound: 2 files", and `git status --short` prints nothing.
2. **Drag and drop from the system**, on each system. From Finder, File Explorer or the file
   manager, drag a PNG screenshot and a text file onto a chat's message box: an outline shows
   while the pointer is over the box, then an image chip with a thumbnail and a file chip appear.
   Press Split, open a second session in the new pane and drop onto its box: only that box shows
   the outline and gets the chips. On a scaled display (Retina, or 150 % on Windows) the outline
   follows the box under the pointer. Paste a screenshot: ⌘⇧⌃4 then ⌘V on macOS, Win+Shift+S
   then Ctrl+V on Windows, a screenshot to the clipboard then Ctrl+V on Linux.
3. **VoiceOver** (⌘F5) on macOS, and Narrator (Ctrl+Win+Enter) on Windows or Orca (Super+Alt+S)
   on Linux where available. In the message box press Shift+Tab: "Mode: Plan" is read. Attach a
   file: the chip list is read as "Attachments" and its button as "Remove <name>". While the
   agent works, send a message: "Message queued" is read. Open Message actions in a running
   session: each item is read with "Stop the agent first".
4. **Shift+Tab**, on each system. With the setting on (the default), Shift+Tab in the message box
   goes Auto, Plan, Accept edits, Manual and back to Auto, and the mode pill follows. Turn off
   Settings → Sessions → "Shift+Tab in the message box changes the mode": Shift+Tab now moves the
   focus back to the previous control, and the mode stays.
5. **The shell on Windows and Linux.** In a chat, press Terminal in its header, or Ctrl+\`. The
   tab reads "Terminal — <folder>". On Windows it runs `pwsh.exe` when it is on the path, else
   `powershell.exe`:

   ```powershell
   Get-Location; $PSVersionTable.PSEdition; Get-ChildItem env: | Where-Object Name -In 'CLAUDECODE','CLAUDE_CODE_ENTRYPOINT','CLAUDE_CODE_SSE_PORT'
   ```

   It prints the session's folder and `Core` (or `Desktop` without `pwsh.exe`), and none of the
   three nested-session markers, also when Peroun was started from a terminal inside an agent
   session. On Linux it runs `$SHELL` as a login shell (`-l` for bash, zsh, fish, ksh and tcsh),
   else `/bin/sh`:

   ```sh
   pwd; ps -o args= -p $$; env | grep -E '^(CLAUDECODE|CLAUDE_CODE_ENTRYPOINT|CLAUDE_CODE_SSE_PORT)=' || echo none
   ```

   It prints the session's folder, the shell with `-l`, and `none`. Type `exit`: the tab shows
   "[process exited]".
