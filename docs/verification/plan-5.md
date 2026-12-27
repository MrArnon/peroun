# Plan 5 verification (0.8.0 editor)

- Date: 2026-12-26
- Machine: an Apple-silicon Mac (macOS arm64); Linux in the `cargo xtask linux` container; the
  Windows build through `cargo xtask windows-check`; the demo build in the test browser driver's
  headless engines for the scene check, with no visible browser and no app window
- Commit range: `main..lane/p5-int`, from the merge of the design and the probe
  (`1059e8f5439c6872e75fcb19a735aef3baa26771`, on top of the 0.7.0 release
  `e9458d639758741a68a4ed7889d89b1eb0350a84`) to the merge of the last fix lane
  (`826321ddfb09a2d118a663fa8d2cbb571e3e5e40`); the plan's work starts at the design
  `6a379172d3b83222884f75660b2bbd845c3f210c`
- Plan: [plan-5-editor.md](../plans/plan-5-editor.md); spec:
  [editor](../specs/2026-12-27-editor.md); tasks P5-S1 and P5-T01 to P5-T19, with P5-T20 holding
  Plan 5b
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). Language servers ran only in
  scratch folders and from `target/lsp-servers/`. Screenshots stay outside the repository.

## Features

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Editing | P5-T03, P5-T08, P5-T10 | Edit in a code, Markdown or HTML tab with the viewer's colours and change overlay; multiple cursors, find and replace, go to line, comment toggling; atomic saves in the file's own encoding and line ends, refused over a change on disk with Show changes, Reload and Keep mine; unsaved text kept across remounts and asked about before a close or a quit |
| Finding files | P5-T04, P5-T11, P5-T12 | A Files view with git marks, "not saved" marks and folders loaded as opened; quick open by name with `name:42`; search in files with match case, whole word, regular expressions and one include glob |
| Git index | P5-T05, P5-T13 | The Changes view's All, Staged and Not staged lists, with counts and each side's diff |
| Language features | P5-T06, P5-T07, P5-T09, P5-T14 to P5-T18 | Diagnostics, hover, go to definition and completion from the owner's installed servers for Python; HTML, CSS, JavaScript, TypeScript and JSON; C#; Rust; C and C++, after the owner turns them on per folder; Settings → Language servers with the program found, "Choose program…" and the folders turned on |

P5-T02 added every interface as types, stubs and slots, moved three chat parts out of the first
chunk to make room, declared every lane's module in the crate roots and gave every new lazy chunk
a budget, before the lanes started. No language task was stopped by the cheap rule.

## Tasks

Blind tests came first for P5-T03 to P5-T18, each on its own branch; the lanes then built against
them. "Fix rounds" counts the review rounds a lane needed before its review was clean; "Merge" is
the merge of its lane into `lane/p5-int`.

| Task | Test commit | Feature commit | Fix rounds | Merge |
| --- | --- | --- | --- | --- |
| P5-S1 Editor probe | the fixtures `297fe4d7c62f0d5f52126a730717d5c3f8f8cb38` | `bbee840471115a7f12621f67e57d35992daaa484` through `872f3d83012d6b77b7f6f4e7e649c4e3ec559913` | none | `1059e8f5439c6872e75fcb19a735aef3baa26771` (into `main`) |
| P5-T02 Interfaces, room and slots | `35cb7e8705020b7c56095301f11642a79df94594` | `5fa0debfb7a86f5343e9b816254ddc2b548dc8e0` | 2, to `4d40f053b3a9286a1668f71bdab0fcd8fbfb2495`; then `1654cd4dfb40eeb9c10128a48f2f035a3b7fa000` | on `lane/p5-0`, the base of every lane |
| P5-T03 Saving files | `4842ef7e85220dc8738db5a0708cc4c125e85aa3` | `f47003b4cb807cac04961d326a0831c859c0e6b6` | 1, to `f41192fc6d3fde9e840699052504fe3e2d421d0c` | `160ec0278b2d8e4023267b9cc1c2bcc1b783e29c` |
| P5-T04 Folder listing and search in the core | `7a5bb69378d68d05fd2422b38c0c2f6bef6d01eb` | `3daf66152de7d59b52524da034fbae51a0bc6a6c` | 1, to `2fcc1e3548a7e06b0d942d221c90c247ab1084b7` | `f74f125a1ee81ab9ed68122c0b2d25bd9943f219` |
| P5-T05 Staged and unstaged changes in the core | `b9c0ea848634d27c7bd22582724bc2d536c80e08` | `95656f61f65eec4221a1a0681d1061a66e8c6d91` | none | `bcc9b21ae7a3f1725ea2b153a129078facc34531` |
| P5-T06 Language server client | `0da29731b171787da4c9887b308316f95ecf4f0a` | `38400b2182cc45b8fb6433d13d373ac070aa0bec`, `7dc73c057825adb788ca4f721b3132ddae838a3b` | none | `d7f70d5d330cb9c04c31ca8bc3c2835eb75ee641` |
| P5-T07 Language features in the core | `c4ed7b5e1eb2e6c2b832c1559e4d598a357531aa` | `a905ccad4ef6bbba7b21a17d5833f204c5f0e416` | 3, to `d16a7b4ebb30ebdf64779fd9d5e6f6204120074f`; then the controller's `a82b16e104c772d3ae76915451d09d1aeea40180` | `d7f70d5d330cb9c04c31ca8bc3c2835eb75ee641` (with P5-T06) |
| P5-T08 Editor view | `78cdb02e2e3c3a8a62118b76b58f6f91d40c02ba` | `eb7b71df0c2db024b1df3bb4efc1bd99d9328b46` | 1, to `5e069e558200ed79e822a900a2ee530a0140f899` | `411ba7eab06be501f95bbae0ae46e00ed01e452f` |
| P5-T09 Language features in the editor | `ced9057a37ffda84f662d7a2ea17b90c3c829165` | `787a110a426e7862182ed01966cd69593b8bb61b` | 1, to `652bb4f4cefc13811b8e6ebdeef6138779a810cb` | `411ba7eab06be501f95bbae0ae46e00ed01e452f` (with P5-T08) |
| P5-T10 Edit mode, saving keys and close guards | `333f5e9cb5911f4baa2a0d4810566a761e053fbc` | `f88b1b23d3fa6a76e0e9c43f591f12690c1fed41` | 1, to `870886f3bb5c417cebce5230117ed032f63b8cfe` | `8727a783b9e41bc80a502e4c4320098fa347f954` |
| P5-T11 File tree | `922139c13cfe98ad35e08eca604b9d4d882ba8e7` | `d1877638d34cae2658d6ffdddfef3f7034afe1c3` | none | `a521fefaa94869633424ec4a26258c956049730c` |
| P5-T12 Quick open and search in files | `7664beda764db7d97570507e902ee4da47eb4668` | `916fa6281ad3e9ed49dc42282607211c5fcbbbe2` | 1, to `f2f4f713538a3b5a90046d5288b0e1f60ae625ca` | `a521fefaa94869633424ec4a26258c956049730c` (with P5-T11) |
| P5-T13 Staged and unstaged in the Changes view | `ab18bce0465d869415cbc246973fd6ffc6580716` | `c897f82dbafe7c3a4a5cc299f15bf90b8de0b160` | 1, to `06654fe4839b480ff833da8247452ffb038b4929` | `3bfe68e213d011fd09a57acdd1ea6c4ad177b8dc` |
| P5-T14 Python | `ca62611213ea282fc86a5f79fbf68a2061debf4e` | `f70ee9c692f2af19f390af6be766fca260ced367` | none | `502d7904b0d64bc289dfcbb8b7c8141085adb84c` |
| P5-T15 HTML, CSS, JavaScript, TypeScript and JSON | `6d9cb7dd73ff252f11a2669bdf21fdee6ba2eccc` | `071659e0fc12c69765fea82de025fbecf3f5a77d` | none | `502d7904b0d64bc289dfcbb8b7c8141085adb84c` |
| P5-T16 C# | `20425eb4929ca946fe9836b04b87bfe6009e3504` | `61128f668b6906224cf85bdce933e3f413bffb47` | none | `502d7904b0d64bc289dfcbb8b7c8141085adb84c` |
| P5-T17 Rust | `892365eff2cda35fb0155ff5396a936847fee11c` | `12fcb5d66da7da6dd3e9945064584178bd20c2ca` | none | `502d7904b0d64bc289dfcbb8b7c8141085adb84c` |
| P5-T18 C and C++ | `c8d714535a096a77677aaaac3a7c85bb8be6a249` | `62937fcd127a29bb87d638a1d9472553bd87ffe7` | none | `502d7904b0d64bc289dfcbb8b7c8141085adb84c` |
| P5-T19 Verification and 0.8.0 | the scene keys (see Demo scenes) | the budget pass `4bb63d4f33b6a056c97b2cb36cad3b4dc3a622fb`, the fix waves below, the scenes and visual fixes, this record | — | — |

P5-T01 is the umbrella: the spec, plan and tasks (`6a379172d3b83222884f75660b2bbd845c3f210c`)
and the two design review rounds (`5f7fb9ae3300f178a4f7b78f6bbe253f6112f5c4`,
`dab193ea00d9974c97ce2364e1f3bb953dbbdc19`).

The lanes a to h started from `lane/p5-0` at `1654cd4dfb40eeb9c10128a48f2f035a3b7fa000` and
merged into `lane/p5-int`; lane L (P5-T14 to P5-T18) started from `lane/p5-int` after lane d had
merged, ran each server in scratch folders only, and merged at
`502d7904b0d64bc289dfcbb8b7c8141085adb84c`. The controller's pass on the merged lanes
(`64dbbde64db2709d3757a50b51c117daed61e41a` to `4b598a2015600f6d098e63b629623547a4423885`)
fixed blind-test mechanics the reviews had named and nothing they check: the language-server test
strings for typos, a non-pinning path lookup for language documents (P5-T07's last finding, in the
otherwise frozen access rule), the Rust blind tests made to build, the non-blocking open flag
taken from `nix`, the UI blind tests pointed at what the code renders, the editor's language
package declared, a Windows check target folder per checkout, ADRs 0014 and 0015 listed as
accepted, and a failed quit-listener removal ignored. Two assertions changed because the reviews
showed them wrong: an applied change list gives "helig world", and a viewer tab's saved shape now
holds `column: null`. After lane L, two stub checks that pinned P5-T02's empty language table
were updated to the filled table (`56a329bbbd5f5104c0562a718791f3ba34fe5fdb`).

## Probe facts

P5-S1 ran before any lane, headlessly in the test browser driver's two engines, in scratch release
builds that only had their file sizes read, against the installed language servers in `/tmp`, and
in the Linux container ([spike S7](../spikes/s7-editor-probe.md)). Its rulings, in short:

1. Moving the chat's queue, question card and diff view out of the first chunk frees 1,976 B; the
   binding cap became P5-T02's measured result of the moves plus 1,536 B (172,748 B), with
   0.6 KiB for P5-T02 and 0.9 KiB for P5-T10 as guidance.
2. `viewer/viewerApi.ts` splits into its own chunk once the file tree imports it, so it is named
   `viewerShared` and counts under that budget.
3. The editor library's six packages and what they pull were pinned to releases at least 14 days
   old; `@lezer/lr` is held at 1.4.13 through the lock and `@codemirror/view` at 6.44.3 until
   2027-01-05.
4. The `editorLibrary` budget of 118 KiB stands: the set the editor tasks name is 115.9 KiB.
5. `process-wrap` 11.1.0 supervises the servers (a job object on Windows, a process group on
   Unix); the two new crates grow the release binary by 48.5 KiB.
6. One test helper replaces layout in tests: no test reads positions or uses the pointer.
7. Lines up to 1,000,000 characters are edited: the library draws only a window of a long line,
   and 10 MiB in one line painted in under 25 ms in both engines.
8. Tokens as decorations: 15 ms for 50,000 lines in all, 0.1 ms for the viewport.
9. The editor drops the bindings that collide with the app's keys, AltGr text and macOS dead keys
   (`Mod-i`, `Mod-g` off macOS, `Mod-Alt-g`, and on macOS `Alt-i`, `` Alt-` `` and
   `Shift-Alt-m`).
10. A child that ignores its input outlives a killed server unless the whole group is killed, so
    each server leads its own process group on Unix; no real server left a child behind.
11. Two servers give their diagnostics only on request, so the client also pulls them after open
    and change, on refresh and when loading ends.
12. Document URIs come from canonical paths: a server that loaded `/private/tmp/x` lost
    `/tmp/x`.
13. `git grep -o` gives the right column only for a line's first match, so the core places later
    matches by a forward search.
14. macOS's own Quit item ends the app without a hook, so ⌘Q became a plain item that reaches the
    guard; the Dock's Quit and logging out still cannot be held.
15. A rename replaces a read-only file on Unix without an error, so read-only is checked before a
    save on every system; the link refusal and the folder flush stay Unix-only.
16. The pinned servers: `basedpyright` 1.40.2, `typescript-language-server` 6.1.0 with
    `typescript` 6.0.3, `vscode-langservers-extracted` 4.10.0, `csharp-ls` 0.16.0 (the newest
    that installs on .NET SDK 8), the pinned toolchain's `rust-analyzer` with `rust-src`, and the
    system's `clangd`.

## Spec changes recorded here

- **The budget pass** (`4bb63d4f33b6a056c97b2cb36cad3b4dc3a622fb`). The merged lanes' first chunk
  was 173,059 B, over the 172,748 B cap, though each lane met it alone. The unsaved-editor
  registry (`editor/dirty.ts`), its guards, saving, the quit answer and the placement of a file
  opened beside the others moved into the lazy chunks `dirty` and `edits`, which the workspace
  loads at mount; notices and the dock badge moved into `notify`, loaded on first use, and
  `useModal` left the first chunk with the lazy close dialog. Each has a 1 KiB budget. The spec's
  Interfaces now say so too. Nothing can be unsaved
  before `dirty` loads, since only lazy editors mark files, and a failed load keeps closes and
  quits from dropping text (amendment 19).
- **Amendment 6 of the final review, reworded.** Peroun's side holds what it says: git runs with
  `--threads=1` and Peroun reads at most a few 64 KiB chunks ahead of its parsing. Git's side
  does not: `git grep` reads each searched file whole into one buffer, so its peak memory follows
  the largest file searched (about 312 MB for a 300 MB file), not the output bound. The stop flag
  still ends it.

## Gates

Run on `lane/p5-int` at `826321d`, after every lane and both fix-wave rounds had merged; the
visual and docs lanes and two harness fixes followed (`8e7d3b3`).

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | Pass in 381.3 s: 1,284 Rust tests run, 1,284 passed, 52 skipped; UI 1,386 tests in 358 files; sidecar 272 in 40 |
| Line coverage, macOS | `peroun-cli` 98.0%, `peroun-docs` 92.2%, `peroun-edit` 88.6%, `peroun-git` 92.2%, `peroun-index` 95.8%, `peroun-lsp` 93.7%, `peroun-paths` 98.0%, `peroun-pty` 96.2%, `peroun-secrets` 91.9%, `peroun-tables` 88.7%, `app/src-tauri` 82.1%, `app/ui` 93.6%, sidecar 98.0%; `xtask` 42.7%, reported, not gated |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | Pass |
| `cargo xtask linux` (a Linux container) | Pass in 790.2 s: 1,284 tests run, 1,284 passed, 52 skipped; the first run filled the container disk in coverage and passed after a prune |
| `cargo xtask lsp all` after `--install all` | Pass in 23 s, all eight groups (see [Languages](#languages)); the CI `language servers` job passed on every run |
| CI on macOS, Windows and Linux | `ci/p5-int-826321d` and its recheck: Linux failed UI coverage once and passed on the recheck; Windows failed `visible_finish_stays_read` twice (a call to the now-lazy notices module counted from outside the visible finish) and macOS failed `restarts_are_limited` twice in three runs (the count after a manual restart was read for equality while automatic restarts followed it). Both harness fixes are in `8e7d3b3`; CI's failure note now carries the assertion text (`736068c`). Later runs found a demo scene too slow under coverage (`fb073cb`) and an early-typing race in a sync test (`c726fc8`). `ci/p5-int-c726fc8` passes on Linux and Windows and `ci/recheck-c726fc8` on all three (its first macOS job was cancelled for want of a runner). |
| Release workflow publishes "Peroun 0.8.0", with the installer sizes | Published with 9 files: aarch64 dmg 9,178,458 B, x64 dmg 9,785,047 B, setup.exe 7,426,829 B, msi 10,670,080 B, portable zip 10,705,370 B, deb 11,983,898 B, rpm 11,986,919 B, AppImage 89,610,744 B; the tap and the bucket point at 0.8.0. |
| Product-name sweep of `app/ui/src`, `sidecar/src` and `app/src-tauri/src` | Pass: no line added since 0.7.0 names a product; the existing hits are identifiers (the default backend's module, its environment variables and command names) |

## Bundle

Measured on `826321d`; the visual lane left the initial chunk unchanged (172,720 B).

`cd app/ui && npx vite build` in each tree, then `gzip.compress(data, 9)` in `python3 -I` on each
built file. The gate's bundle step was replayed separately with the repository's own `xtask::budget`
functions (`required_lazy_budgets`, `measure`, `check`, `check_lazy`) after the same `vite build
app/ui --outDir target/ui-dist --emptyOutDir` that `cargo xtask check` runs. There is no `cargo
xtask` subcommand for the bundle step alone; a scratch binary outside the repository called the
budget functions.

| Part | Budget | 0.7.0 | P5-T02 head `4d40f05` | 0.8.0 head `826321d` | Change from 0.7.0 |
| --- | --- | --- | --- | --- | --- |
| Initial JavaScript | 170 KiB gate; plan cap 172,748 B | 173,188 B | 171,964 B | 172,720 B (gate's measure 172,970 B, 168.9 KB) | −468 B; +756 B over `4d40f05` |
| Initial CSS | 20 KiB | 9,404 B | 9,523 B | 9,523 B | +119 B |
| `QueueList` | 2 KiB | in the first chunk | 1,020 B | 1,015 B | moved |
| `QuestionCard` | 2 KiB | in the first chunk | 970 B | 970 B | moved |
| `DiffView` | 3 KiB | in the first chunk | 1,182 B | 1,185 B | moved |
| `wordDiff` | 2 KiB | in the first chunk | 390 B | 390 B | moved |
| `EditorView` | 16 KiB | new | 215 B (placeholder) | 11,950 B, plus 1,090 B CSS | new |
| `editorLibrary` | 118 KiB | new | 119,454 B | 120,717 B (gate: 117.9 of 118 KB) | new |
| `editorLanguage` | 7 KiB | new | 66 B (placeholder) | 6,045 B, plus 324 B CSS | new |
| `editorShared`, two files | 6 KiB | new | not built | 1,567 B (519 and 1,048 B) | new |
| `ExplorerPanel` | 6 KiB | new | 83 B (placeholder) | 5,183 B, plus 749 B CSS | new |
| `UnsavedDialog` | 2 KiB | new | not built | 894 B | new |
| `QuickOpen` | 3 KiB | new | 78 B (placeholder) | 1,865 B, plus 557 B CSS | new |
| `SearchPanel` | 5 KiB | new | 81 B (placeholder) | 2,170 B, plus 752 B CSS | new |
| `LanguageSettings` | 3 KiB | new | 85 B (placeholder) | 813 B | new |
| `ChangesView` | 16 KiB | 1,953 B, plus 847 B CSS | 1,955 B, plus 847 B CSS | 3,118 B, plus 892 B CSS | +1,165 B JS, +45 B CSS |

Other chunks that changed (not in the task's list): the budget pass's `edits` 835 B, `dirty` 851 B,
`notify` 542 B and `useModal` 470 B (1 KiB each); `viewerShared` now seven files, 6,363 B of 8 KiB
(0.7.0: five files, 5,611 B); `ViewerView` 4,302 B (0.7.0: 4,178 B); `CodeView` 5,363 B (0.7.0:
5,926 B). All built files together: 934,611 B (0.7.0), 1,097,131 B (0.8.0).

Checks:

| Check | Figures | Result |
| --- | --- | --- |
| Moves free at least 1.75 KiB (1,792 B) below 0.7.0 | P5-T02's commit `5fa0deb` records 173,189 B → 171,256 B after the three moves alone (1,933 B freed); that state was never committed, so it was not rebuilt here. This build's 0.7.0 is 173,188 B (1 B from the record). | Pass (1,933 B) |
| The same against `4d40f05` as built (moves, placeholders and the two focus fixes) | 173,188 − 171,964 = 1,224 B | Below 1,792 B — the placeholders (+582 B) and fixes count here, so this reading does not hold; see concerns |
| The 0.8.0 head against 0.7.0 | 173,188 − 172,720 = 468 B below | Not 1.75 KiB below (expected: the cap allows up to 1.5 KiB over the moves' result) |
| Within 1.5 KiB (1,536 B) over the moves' result, `4d40f05` as the caller defined it | 172,720 − 171,964 = 756 B | Pass |
| Under the binding plan cap 172,748 B (P5-S1's moves 171,212 B + 1,536 B, ledger ruling) | 172,720 B (172,714 B in the gate's out dir) | Pass, 28 B headroom |
| Under P5-T02's own cap 172,792 B (171,256 + 1,536) | 172,720 B | Pass, 72 B headroom |
| Gate: initial chunks under 170 KB JS / 20 KB CSS | 168.9 KB and 9.3 KB by the gate's deflate | Pass |
| Gate: no lazy chunk without a budget, none over its budget, none loading up front | `check_lazy` returned Ok over all 53 budgets; every budgeted chunk built | Pass |

The "1.75 KiB below 0.7.0 after P5-T02's moves" check is read as the moves alone (1,933 B, from
`5fa0deb`), since that state was never committed; `4d40f05` as built is 1,224 B below.

## Binary

`cargo build --release -p peroun --features tauri/custom-protocol` with each tree's own UI build, as
in Plan 4. Only file sizes were read; no binary was run.

| Build | `target/release/peroun` | Change | Build time |
| --- | --- | --- | --- |
| 0.7.0 (`v0.7.0`) | 12,887,424 B | — (same as the Plan 4 record) | 198 s |
| 0.8.0 head (`826321d`) | 14,160,960 B | +1,273,536 B (+1.21 MiB, +9.9 %) | 253 s (from a cold target dir) |

Where the growth goes (estimates):

| Part | 0.7.0 | 0.8.0 | Change | How measured |
| --- | --- | --- | --- | --- |
| Embedded interface (all `dist` files, brotli quality 9 as the framework embeds them in release) | 982,204 B | 1,133,613 B | +151,409 B | `brotli -q 9` per file, summed; raw `dist` 3,618,517 → 4,102,056 B |
| `peroun-lsp` machine code | — | 111,792–244,004 B | new | estimate, see below |
| `peroun-edit` machine code | — | 15,272–17,956 B | new | estimate, see below |
| The rest (the editor, file, search and git code in the app crate and the existing crates, their dependencies, unwind tables and constants) | | | about +0.9–1.0 MiB | remainder |

The two new crates' share is an estimate: `cargo bloat` is not installed (nothing was installed for
it). A second release build with `CARGO_PROFILE_RELEASE_STRIP=false` (17,822,568 B unstripped, 194
s, in a scratch target dir since deleted) was read with `nm -n -m`, and each `__text` symbol's size
taken as the distance to the next symbol. The low figure counts symbols whose v0-mangled path starts
in the crate (as `cargo bloat` attributes them); the high figure counts every symbol that names the
crate anywhere, including generic code instantiated over its types by the app crate. With LTO and
one codegen unit, code inlined into the app crate's callers is not counted, and unwind tables and
constants are left out. So the two crates are roughly 127–262 KB of the 10.15 MB `__text` section,
about 1–2 % of the shipped binary. `.rlib` sizes were not used: with LTO they hold bitcode and say
nothing about the linked size. The installer sizes come from the release workflow, not this check.

## Languages

`cargo xtask lsp --install <group>` was run per group first (to time each), then `cargo xtask lsp
--install all` once (5 s, rc 0, everything already present), then `cargo xtask lsp all` (23 s, rc 0,
every group passed). Installs went into `target/lsp-servers/` only. Time to the first diagnostic
came from a scratch probe (outside the repository) that drives `peroun_lsp::server::Server` the way
`sample::check` does: start, wait for Ready, open the sample's file, wait for the first non-empty
diagnostics. The probe ran three times per language and copied each sample to a temp folder; the
median is shown. The "sample test" column is nextest's time for the ignored `*_sample` test (it also
asks for the definition and shuts the server down).

| Language group | Server, pinned | Install command (row hint; `cargo xtask lsp --install <group>` does it locally) | Install time | Start → first diagnostic (of which open → diagnostic) | Sample test | `cargo xtask lsp <group>` | Cheap rule |
| --- | --- | --- | --- | --- | --- | --- | --- |
| python | basedpyright 1.40.2 | `npm install -g basedpyright` | 19 s (npm 16 s) | 399 ms (302 ms); runs 392–408 ms | 0.61 s | passed in 6 s | passes (P5-T14) |
| typescript | typescript-language-server 6.1.0 with typescript 6.0.3 | `npm install -g typescript-language-server typescript@6` | 5 s (1 s + 0 s) | 428 ms (364 ms); 425–465 ms | 0.67 s | 1 s | passes (P5-T15) |
| html | vscode-langservers-extracted 4.10.0 | `npm install -g vscode-langservers-extracted` | 6 s | 222 ms (4 ms); 208–251 ms | 0.49 s | 1 s | passes (P5-T15) |
| css | vscode-langservers-extracted 4.10.0 | the same | 2 s | 138 ms (4 ms); 134–163 ms | 0.37 s | 1 s | passes (P5-T15) |
| json | vscode-langservers-extracted 4.10.0 | the same | 3 s | 124 ms (3 ms); 123–128 ms | 0.50 s | 1 s | passes (P5-T15) |
| csharp | csharp-ls 0.16.0 (.NET SDK at `~/.dotnet`, already present) | `dotnet tool install --global csharp-ls --version 0.16.0` (locally `--tool-path target/lsp-servers/csharp`) | 5 s (tool 3 s) | 2,461 ms (2,158 ms); 2,413–2,521 ms | 3.04 s | 3 s | passes (P5-T16) |
| rust | rust-analyzer 1.100.1 (20ddd0171 2026-11-25) with rust-src, the pinned toolchain's | `rustup component add rust-analyzer rust-src` | 5 s (1 s + 2 s); see note | 2,718 ms (2,705 ms); 2,702–2,864 ms | 4.21 s | 5 s | passes (P5-T17) |
| cpp | clangd from the system tools, not pinned: Apple clangd 21.0.0 (clang-2100.3.34.2) at `/usr/bin/clangd` | `clangd` (the system's compiler tools or package manager) | 0 s (only reports the version) | 37 ms (15 ms); 35–42 ms | 0.62 s | 1 s | passes (P5-T18) |

Notes:

- No language was stopped by the cheap rule: P5-T14 to P5-T18 all passed (ledger: lane L clean).
  Java, Kotlin and Scala are Plan 5b by Decision 31.
- Rust: the shared toolchain in `~/.rustup` has neither `rust-analyzer` nor `rust-src`, and `rustup
  component add` would write there, outside `target/lsp-servers`. So the rust rows ran with
  `RUSTUP_HOME=target/lsp-servers/rust/rustup-home`: toolchain 1.100.1 installed there first (9 s,
  minimal profile plus `rust-toolchain.toml`'s components), then `cargo xtask lsp --install rust` (5
  s) and `cargo xtask lsp all` (whole run under that home; the other groups do not use rustup).
  P5-T17's lane used a temporary home the same way. Nothing was added to the user's toolchain.
- Install times are on warm npm and NuGet caches (other lanes installed the same versions), so a
  cold machine takes longer; npm and dotnet still write to their user caches (`~/.npm`,
  `~/.nuget/packages`).
- `cargo xtask lsp --install all` stops at the first group that fails, so a machine without the .NET
  SDK or `rustup` stops there; here none failed.
- Linux was not measured in this check (the controller's `cargo xtask linux` run and the CI `lsp`
  job cover it). The lane records give Linux container figures: python 0.27 s, csharp 3.2 s, rust
  1.3 s, cpp 0.05 s (clangd 14.0.6).

## Browser checks

On the demo build served on `127.0.0.1`, headlessly in the test browser driver, from
`lane/p5-v` (`9f5d153` scenes, `bd17050` fixes): the 11 new scenes plus `chat`, `live`,
`settings` and `viewer-code`, in light and dark, at 1280×800, 900×700 and 1280×1200.

- 90 of 90 states pass: no page scroll, `.app` fills the window, and in `editor`, `files` and
  `search` no element sticks out of its box. No console errors.
- A fresh load of the empty app fetches none of `editorLibrary`, `EditorView`, `editorLanguage`,
  `ExplorerPanel`, `SearchPanel`, `QuickOpen`, `LanguageSettings`, `UnsavedDialog`, `QueueList`,
  `QuestionCard` or `DiffView`; `chat` and `live` fetch the chat parts they show.
- With each new scene open, no request leaves the app's origin; typing in `editor`, a search and
  a quick open make none.
- Defects fixed in one wave and shot again: the staged diff of an added file showed a fake old
  line (`@@ -1,1`; now `@@ -0,0`), and the language settings styles reached other Settings
  headings (now their own class); editor buttons, the drawn selection and tooltips were styled.
- Accepted: search result line numbers are not a fixed width, so text after 1- and 2-digit
  numbers is ragged; in `editor-language` the hover and the completion list sit close together.

## Final review

Four reviews of the merged lanes on `lane/p5-int` (`612465d17cc955339f2213137517ba5442edc0bb`,
after the budget pass): the core (saving, files, git, guards), the language client, the editor UI
and routing, and a security sweep across all of them. Each finding with a test file was measured
in a scratch harness outside the repository; no app binary ran.

| Area | Verdict | Findings |
| --- | --- | --- |
| Core | Not ready: 1 Critical, 1 Important, 4 Minor | A fixed-string search built one hit per occurrence before the 2,000 cap, gigabytes from one keystroke; a file its owner cannot write was replaced on Unix when any write bit was set; folders inside `.git` were listed and searched; Show changes hid a line-end change under `core.autocrlf`; an interrupted save left its temporary file; the close guard failed open without the `edits` chunk |
| Language client | Not ready: 4 Important, 3 Minor | A server's request id decoded into a whole value; replacing all matches applied changes in quadratic time under the hub lock, hanging quit; the diagnostics limit keyed by URI text, not document; status events with no rate limit; server-named URIs touching the disk on the event thread; kept completion items uncapped; servers being stopped surviving quit |
| UI | Not ready: 4 Important, 6 Minor | Save All stopped at the first failure; parked text unreachable outside edit mode; a dialog left open in a hidden tab disabled every shortcut; a guard's save asked about line ends under its own dialog; then closing a pane asked about tabs it kept, silent guards without `edits`, column units differing across lanes, a save after a remount on the old base, a stale mark after a reload into a too-long file, and quick open's Enter during composition |
| Security | Not ready: 1 Important, 2 Minor | Applying many changes in quadratic time under the hub lock (also a quit hang); server-named URIs resolved before any lexical check; a completion edit's range not tied to the cursor |

The controller's rulings, in two rounds of fix waves of three lanes each (core, language client,
UI):

- **Round 1.** Fix every finding with the reviewer's fix unless a better one exists, each with a
  test that fails without it; refuse a `cwd` inside `.git`; Show changes without the user's
  line-end conversion; sweep stale temporary files before a save; effective write access decides
  read-only on Unix; cap the changes of one flush and tie a completion edit to the request's
  line; guards that never let a close or quit through while a file is dirty; one column unit,
  UTF-16, end to end. The language client was ready after it. The core was not: Peroun's search
  output channel was unbounded and git's own peak followed its output (R1). The UI was not:
  parked text could flip back once a tab re-rendered (I-1), and refusals without the guards were
  silent.
- **Round 2.** `git grep` with `--threads=1` behind a bounded channel, a line done at its first
  unplaceable `-o` record, and no zero-length hit past the window; a folder-internal diagnostics
  URI resolved on a helper thread with a deadline; parked text latched per path; a refused close
  or quit always names the files; no reliance on importing a failed chunk again. All three areas
  were ready after it.

Results:

- **Core**: `f59999dd92f73bd44e00b398987fa5bb9a4374d7` to
  `7175dd7d4e12ac1622b2478a6e255ee0683517ce`, twelve commits, merged at
  `ca25b2f198f910d7c3ca920bedf6f30435767eb2`. Ready after round 2, with two Minors, M-A and M-B
  (see Known limits).
- **Language client**: `01ae2339b3b9c84d91b48132e784d8d01f2e2830` to
  `c5f99b98c4027ab140941ac34ee7fa2d4430d39f`, eight commits, merged at
  `f1a6384a6d3974f0a4ce91090197cc6aa6432344`. Ready after round 1; round 2 fixed its one Minor
  (R1) and a nit, and two nits are left (see Follow-ups).
- **UI**: `409ef803dfd9e874c296a103b1d153467ff49baf` to
  `513eef3971ff1e194889e878d17e18ca76066c36`, ten commits, merged at
  `826321ddfb09a2d118a663fa8d2cbb571e3e5e40`. Ready after round 2, with one nit; the first chunk
  at 172,736 B, 12 B under the cap.
- The spec records every ruling under "Amendments from the final review", 1 to 21.

## Manual checks added

An "Editor (0.8.0)" list for [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), in
that file's form, for macOS, Windows and Linux in a release build: an edit and a save while an
agent edits another file in the same folder; the agent changing the file being edited, with and
without unsaved text; ⌘S or Ctrl+S, Save All, ⌘W on a tab with unsaved text, closing the window
and ⌘Q or Alt+F4 with unsaved text; composition with a Japanese input method (in the editor and in
quick open) and dead keys; the menu's Undo and Redo; the system's screen reader on the editor, the
file tree and quick open; a save over a file another program holds open (Windows); a file with
CRLF and one with mixed line ends; each installed language server's consent, diagnostics, hover,
definition into a read-only library file and completion; Settings → Language servers' "Choose
program…"; the notification and the dock badge now that their code loads on first use, and a quit
right after start; a fresh start of the release build requesting none of the editor's chunks; every
row of the "Editor probe (P5-S1)" list again; and About Peroun shows 0.8.0. The probe's own rows
(the menu's Undo and Redo, composition, the screen reader, large files, the quit paths on each
system with the Dock's Quit as the known limit, a UI reload, input sources, cursor keys under
window managers, and the Windows save cases) were already in the file. The steps for the four
that matter most are under [Open: maintainer](#open-maintainer).

## Known limits

- A save checks the file's hash a last time just before its rename; a change in the few system
  calls between the two is overwritten.
- On Unix a file with several hard links is not saved ("This file has other names on disk; it is
  not saved here"); on Windows, where the standard library gives no link count, a save splits it
  from its other names.
- A save drops a file's extended attributes and access-control lists, and on Windows its hidden
  and system attributes; on Unix the saved file takes the saving user's owner and group.
- A file with a line over 1,000,000 characters is viewed, not edited (P5-S1 raised the task's
  100,000 to that).
- A completion's extra edits, such as an import it would add, are not applied.
- Search patterns run over bytes: regular expressions are git's extended syntax, and "Match
  case" off folds ASCII letters only.
- `git grep` reads each searched file whole, so git's peak memory follows the largest file
  searched (a 300 MB file: about 312 MB in git), whatever the output bound (M-A).
- A line cut at the 256 KiB search window with many matches past it can use up the output
  bound: files after it in that run are not placed, and the view says "Showing the first 2,000
  matches" over fewer hits (M-B). A single matching line over 32 MiB shows no match and the same
  line.
- No backups of unsaved text, and no editor tabs across a restart.
- When a clean editor reloads a file changed on disk, its undo history is cleared.
- A session rewind restores the files the agent changed over the owner's saved edits to them;
  the rewind dialog lists the files.
- Files in legacy encodings (anything but UTF-8 and UTF-16 with a BOM) open read-only.
- Changes reach the file tree when the window gains focus, a turn ends, a file is saved inside
  the folder or Refresh is pressed; there is no file watcher.
- No staging, unstaging, committing or discarding: the Changes view only shows them.
- Language features are diagnostics, hover, go to definition and completion only, for editors
  whose file lies in a known folder; read-only viewer tabs and picked files outside every known
  folder never start a server.
- Servers' children end with the process group on Unix and the job object on Windows (P5-S1's
  E6); a child that starts a process group or session of its own on Unix is outside the group's
  kill.
- A UI reload leaves the core's language documents open, so their servers run until quit.
- The editor offers completion on a fixed set of trigger characters: the servers' own lists do
  not reach the web view.
- On macOS the Dock's Quit and logging out end Peroun without asking about unsaved text; ⌘Q, the
  app menu's Quit and the window's close button ask.
- When the `edits` chunk fails to load, it is not loaded again: closes and quits that would drop
  text stay refused with "Part of Peroun could not load. Save your work with Copy text and
  restart Peroun." until a restart.
- Java, Kotlin and Scala, and any language the cheap rule stops, are Plan 5b (P5-T20); no Plan 5
  language stopped.
- `editorLibrary` is 117.9 KiB of its 118 KiB budget: the next library feature needs room made
  first.
- The first chunk had 12 B of headroom under the plan's cap at the fix waves' merge (172,736 B of
  172,748 B); the next feature in it needs room made first.

## Process notes

The plan's rule is that no commit skips the hooks. Four lanes broke it, each recorded when
it happened and the rule kept:

- P5-T02's implementer committed the blind-test merge
  (`b9d9efd9e3db0aa333ba4fccf22fbc88e00a9081`) with `--no-verify`: the hook could not load the
  workspace in the middle of the merge.
- P5-T03's blind-test merge (`c0ee24b7d6bec6563b2c072a166a020ca8662aaf`) skipped the hook because
  the blind tests were not formatted; the next commit formatted them.
- P5-T07's two fix commits (`f58492ffbaa60629d7989e7a0bc5293cf35839f5`,
  `d16a7b4ebb30ebdf64779fd9d5e6f6204120074f`) skipped it because typos failed on P5-T06's blind
  tests on the base; `cargo xtask commit-msg` passed on both messages.
- P5-T14 to P5-T16's commits skipped it for the same typos failure on the base; P5-T17
  cherry-picked the typos fix instead. The controller's first fix-pass commit
  (`64dbbde64db2709d3757a50b51c117daed61e41a`) fixed typos on `lane/p5-int`.
- Each lane's gate ran on its own, and the controller's full check on the merged lanes covered
  every skipped hook.

## Follow-ups

One line each, from the reviews, the lanes and the gates; P5-T20 holds the Plan 5b scope.

- Skip files above a size before `git grep` reads them, so git's peak no longer follows the
  largest file (core re-review 2, M-A).
- Run the `-o` placement again from the next file when a cut line used up the output bound, and
  do not mark that result capped (core re-review 2, M-B).
- Keep the language client's resolve budget per server rather than hub-wide (lsp re-review 2,
  N2), and avoid one thread per unmatched folder-internal diagnostics URI (N3).
- Bail out of the viewer's dirty-set update when nothing changed, so a mark toggle does not
  re-render every viewer tab (UI re-review 2, N1).
- Start servers outside the hub's state lock (P5-T07, M3), give two documents of one path their
  own URIs (M4), and close the core's language documents on a page load (M5).
- Pass each server's trigger characters to the web view at the next interface change.
- Link the "No language server" status item to Settings → Language servers.
- Say in the file tree whether a link inside the folder leads to a file or a folder, so a link to
  a file opens instead of listing.
- Virtualise the file tree's rows for folders near the 10,000-entry bound.
- Count a session restored in the middle of a turn as busy from the start, not from its next
  change.
- Drop `dirty.saveAll`, which only a blind test uses.
- Document `ViewerState::path_of` (P5-T07, M9).
- Take `@codemirror/view` 6.44.4 or later from 2027-01-05, and update the spec's Interfaces to
  name the lazy `dirty` registry.
- Watch the old `peroun-index` test `non_jsonl_not_reported`, which failed once under load on
  `lane/p5-0` and passed three times alone.

## Open: maintainer

None of these has been done; each needs a person at a real desktop with a release build of 0.8.0.

1. **The agent and the owner in one folder.** Open a session in a scratch repository, open one
   of its files from the Files view and type a line without saving. Ask the agent to change that
   file: the bar "The file changed on disk" shows; press "Show changes", then "Keep mine" and
   save: the file holds your text. Ask it again, then press "Reload": the agent's text shows and
   the "not saved" mark goes.
2. **The quit guards.** With unsaved text in three files, press ⌘Q (Alt+F4 on Windows and Linux):
   one dialog names all three; Cancel keeps them; Save All saves them and quits. On macOS, Quit
   from the Dock ends Peroun without asking: the known limit.
3. **A language server.** Run `cargo xtask lsp --install all`, choose
   `target/lsp-servers/` programs where Settings → Language servers says "Not found", and open the
   Python sample under `fixtures/editor/lsp/python/`. Press "Turn on": the error is underlined,
   F12 on the call opens the defining file, and a hover shows its text. Quit: no server process is
   left (`pgrep -f langserver` prints nothing).
4. **Composition and the screen reader.** Type Japanese in the editor with the system's input
   method, then switch on VoiceOver, Narrator or Orca and move through the editor, the file tree
   and quick open: each reads its name, and the tree reads folders as expanded or collapsed.
