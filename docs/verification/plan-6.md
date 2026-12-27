# Plan 6 verification (0.9.0 other agents)

- Date: 2026-12-27
- Machine: an Apple-silicon Mac (macOS arm64); Linux in the `cargo xtask linux` container; the
  Windows build through `cargo xtask windows-check`, and the Windows-only sidecar and lookup tests
  on the hosted Windows runner; the demo build in the test browser driver's headless engines for
  the scene check, with no visible browser and no app window
- Commit range: `main..lane/p6-int`, from the design (`fe30c3288f28515454e584cf2ecb38f930bd66b5`,
  on `lane/p5-int`), merged with the 0.8.0 release (`f5788de16216626ce898969122c5e731eb8c0591`) at
  `f872f2afb42438b4271865541e4aa06adcd17bac`, to the second integration pass
  (`6701c3b09e434002a8747654a44b6f632bf9e87f`) and the verification lanes after it
- Plan: [plan-6-other-providers.md](../plans/plan-6-other-providers.md); spec:
  [other providers](../specs/2026-12-28-other-providers.md); tasks P6-S1 and P6-T01 to P6-T13,
  with [P6-T14](../tasks/P6-T14-other-providers-follow-up.md) holding Plan 6b
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). Real agent programs ran only in
  P6-S1, in scratch folders under `/tmp`, and were asked `initialize` and `session/new` only: no
  prompt reached a real agent and no model was reached. Every other test drives the synthetic
  fake agent (`fixtures/acp/fake-agent.mjs`). Screenshots stay outside the repository.

## Features

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Running other agents | P6-T03, P6-T04, P6-T08, P6-T10 | A session with any installed agent program that speaks the Agent Client Protocol, chosen in the new session dialog: replies and thoughts stream, tool calls show their file links and diffs, interrupt cancels, and the agent's command shows in the tab's tooltip, the status strip and the sidebar's badge. One process per session, at most 16 programs at once, every one ended with its session, with the sidecar and at quit |
| In the chat | P6-T05, P6-T11 | Permission cards with "Allow once", "Allow always" and "Deny" as the agent offers them; the sign-in card; plans with their statuses as text; the agent's modes in the composer (Shift+Tab cycles them) and its models and options in an options menu |
| Agents and consent | P6-T06, P6-T07, P6-T12 | Settings → Agents: the seven table programs found on the login shell's `PATH` or "Not found" with the tool that installs each, "Choose program…", "Check" (what the agent offers), "Read sessions", "Forget", and custom agents added with their own arguments. A native dialog asks before a program first runs |
| History | P6-T06, P6-T09, P6-T10 | An agent's own session list in the sidebar, with its badge, found by title, read on the owner's action and after one of its sessions closes; "Resume" starts the agent on it and the agent replays it |

P6-T02 added every interface as types, stubs and slots, moved `PlanCard` and `HooksItem` out of
the first chunk to make room, declared the new crate and every lane's module, and gave every new
lazy chunk a budget, before the lanes started. P6-S1's rule moved one table row, `goose acp`, to
Plan 6b; the other seven landed.

## Tasks

Blind tests came first for P6-T02 to P6-T12, each on its own branch; the lanes then built against
them. "Fix rounds" counts the review rounds a lane needed before its review was clean; "Merge" is
the merge of its lane into `lane/p6-int`.

| Task | Test commit | Feature commit | Fix rounds | Merge |
| --- | --- | --- | --- | --- |
| P6-S1 Other providers probe | the Windows runner's checks `4302f454a61e0150d10482299c0910db7ee89d62`, then `d3ed68d9dd4b067f26307c593c23ceb6330bf441` | `b27b9a61e10a5291e5b33612697bd331de370ad2`, `10ef99135f035fa2fa8e1d65a214bfe3f136c49e` and `d5eee7da797a5b902cfbe5246ac171560224d735` | none | `761d674a8b99265deb34307385fbfa2f7305e7ff` (into `lane/p6-0`) |
| P6-T02 Interfaces and room | `c1836fec2317c2ca454847b92b53ae9be61da40d` | `9f755638af5d774a6c3f102aa6db955fcb77cece`, `f2fbed6f48f27c701776fd14369206aff0e9ffac`, `ebc42fda587f4e0d7bb327492db5063267e5a527`, `7d5f902d97805f628481de62355b479479ebc79f` | 1, to `587033f8ac014c16c73aa39e91edb49c1dcf2cf9`; the spec's record `aeeb7ee6e5f7f8c78b1c9be5243e166384740bf1` | on `lane/p6-0`, the base of every lane |
| P6-T03 Agent connection | `8f46c67eb1062019094328950020e03180927c06` | `6d06d5b9fd8cde5689e91b866749f3d4fd99eec9` | 3, to `ec1aacfbeaf1d7a056b87b50ce590c7ccf3c33b4` | `326a94b8f905f2cbd6b7068b4f0840910d6975a1` (lane a) |
| P6-T04 Sessions and prompt turns | `6a6eb36f8339acca39e1ec8e8ceb5cfc6fbc9bbd` | `8c36d3baedb92302070b3fa607ff973ff36d2ccf` | none | `326a94b8f905f2cbd6b7068b4f0840910d6975a1` (lane a) |
| P6-T05 Permissions, modes, options and sign-in | `61dc386559940589b67e8c680605ef605f0c91c7` | `df07d29ebb1068a4663c8ce8669c7b2907ede9c0` | none | `326a94b8f905f2cbd6b7068b4f0840910d6975a1` (lane a) |
| P6-T06 Listing and describing | `45cdacc3eb4fd84222ac910c47b4b014ad257857` | `dd7fd43256b7e51a5c9e18c605cacc677d5bebd8` | none | `e6cf3282ea063e67a35701d3ae75153965ae7dd2` (lane a2) |
| P6-T07 Agent table, settings and consent | `870319921f23f58155349982f0a8ca4f62aaa4d2` | `c489c64a48d42491398494021ff7935b9bc50060` | none | `2b0840734ccde893b4a04d1c66ccdc1b106bbf86` (lane b) |
| P6-T08 Agents in the host | `5c1ecdf559668f0a473ab2aa13a29a32033de877` | `5e959199074fb5a959e5c0964bf4a380bac7989a` | 1, to `feb506cde4c041e4ef8a737f5857bc23e8ac5ee8` | `2b0840734ccde893b4a04d1c66ccdc1b106bbf86` (lane b) |
| P6-T09 History from agents | `68d3d3b72baba81ec5dea7f6c7ec88160bea20e1` | `8e60fac9a44cd56e42bbf46bb57d5ca70dc08dc3` | 3, to `6c59ecd8089aa8568dcd2626fae91cfa89f057dd`; not clean in the lane: its last two findings needed frozen files, fixed in the integration pass (`e8c8149bbfb19be525fbbec87686f18932744882`, `01836a34cd4136ac16f33695a483612b5d5f2a17`) | `d37c614ed9ad95ca1a2d9cdb2d54d2da3071592e` (lane c) |
| P6-T10 Choosing an agent | `5769709a916fe0e262e470b0cb3d6fc41f6b163b` | `7ad98fa08929a3d63574f570d85767e0de1bb1de`, `92a7ed7194b8cc4057da5aa179bd1bb62dad30b1` | 2, to `af366d3a501e4398311826d7610c0502ced89adf` | `ada6366070248eb64203c633a7717bc0118d9217` (lane d) |
| P6-T11 Agent sessions in the chat | `cf9204f2ff2ec978301a1e141509595ea2556f27` | `6d8f3f88b45ea0a03b54e9542d44b832567c99eb` | 3, to `0cdacbb1e9d49f1c7619a3a49528c396770a4415`; not clean in the lane: the first chunk was 87 B over the plan's cap, fixed in the integration pass's budget pass | `7a0548a176e15429faec1d858712499844299cb2` (lane e) |
| P6-T12 Settings → Agents | `4f3bf33affcc3bba5887904cafd54de0a50a9046` | `cf13b4b871d943be02da4ebc5d5a2f15f6543715` | 1, to `2882e2ec5e539338c0b9fe60117b78d37da0d645` | `ada6366070248eb64203c633a7717bc0118d9217` (lane d, with P6-T10) |
| P6-T13 Verification and 0.9.0 | the cross-lane tests (see Cross-lane tests) and the scene keys | the integration passes below, the fix wave, the scenes and visual fixes, this record | — | — |

P6-T01 is the umbrella: the spec, plan and tasks (`fe30c3288f28515454e584cf2ecb38f930bd66b5`)
and the design review rounds (`9c72d5f9f44fc9804a730616b27503b8c2a26e7b`,
`787f3da681fc58cdeaae9ff396f8327ed71f48fb`, `112811c4dbabeb8b464958c341989a37cdf17aec`): the
first review found 2 Critical and 22 Important findings, the second 6 Important, the third
4 Minor; Decisions 38 to 64 came from them.

The lanes a, a2 (after P6-T03), b, c, d and e started from `lane/p6-0` at
`aeeb7ee6e5f7f8c78b1c9be5243e166384740bf1` and merged into `lane/p6-int` without conflicts. The
first integration pass (`e8c8149bbfb19be525fbbec87686f18932744882` to
`55453971da8e913ece9d2d10ecce8b1657808d68`) did what no lane could: `Launch` exported from the
frozen crate root; the stub checks of P6-T02 that the lanes made real retired as a test-contract
update (`01836a34cd4136ac16f33695a483612b5d5f2a17`, `4351114fe05d9506f2a9d9c54ce0e980934723fd`);
ADR 0016 listed as accepted; `maskSecrets` safe at any length; the fake agent's start flood in the
same tick as its `initialize` answer; the sidecar's version in the bundled manifest and one shared
client version (`fa6d56420ef64732f9e37c241755d2ba0538ca60`); the agent modules public for their
tests; and the budget pass (see [Spec changes](#spec-changes-recorded-here)). The second pass
(`f6a27384e3e8569ac608bee68e64244de61d4fc9` to `6701c3b09e434002a8747654a44b6f632bf9e87f`) came
after the fix wave: "Allow once" hidden end to end, a tool card fitting one event whatever its
other fields escape to, a quadratic split of long text pieces (130 s to 0.7 s under coverage),
the core's coverage above 81 %, and the final review's amendments in the spec.

## Probe facts

P6-S1 ran before any lane, on macOS and in the Linux container, with real agent programs asked
`initialize` and `session/new` only, scratch release builds whose file sizes alone were read, and
the Windows checks on the hosted runner ([spike S8](../spikes/s8-acp-probe.md)). Its rulings, in
short:

1. 0.8.0 left 1,360 B under the gate, so P6-T02 first moved `PlanCard` and `HooksItem` into lazy
   chunks (376 B freed); the binding plan cap became 172,344 + 1,536 = 173,880 B.
2. P6-T02's graph adds 385 B; `agents/agentsApi.ts` splits into a chunk of its own, named
   `agentsShared` with a 2 KiB budget.
3. The protocol library bounds its input (`maxMessageBytes`, 32 MiB by default), but adds
   146,868 B (37,945 B gzip) to the sidecar's client side and released 14 versions in five weeks:
   Peroun keeps its own bounded client (Decision 2).
4. The skeleton of `peroun-agents` adds 49,616 B to the release binary; only that crate enters the
   lock.
5. The table keeps seven rows: `goose acp` answers `session/new` with "Internal error" until its
   own configuration has run in a terminal, not with the sign-in error, so it moves to Plan 6b.
6. `kimi acp` is the program installed with `npm`, licence MIT; the older `uv` package is
   archived and never answers `initialize`.
7. Each row is pinned to its newest release at least 14 days old on 2026-12-26 (see
   [Agents](#agents)).
8. The sign-in error is any `-32000` answer to `session/new`, `load` or `resume`, whatever its
   message.
9. A sign-in method that runs in a terminal (four rows offer only such a method) carries
   `terminal: true` and has no "Sign in" button.
10. Tool cards fall back to the title for their summary, draw no empty diff and show the title's
    note in parentheses.
11. A `session/load` replay sends text runs as whole messages, never deltas (10,000 updates make
    2,501 events instead of 11,001), and a passed period budget drops every later bulk event of
    that period.
12. `MAX_PERIOD_TOOL_STATE_BYTES` stays 32 MiB: the 3 MiB replay's peak resident memory of 304 to
    313 MiB (about twice `MAX_SESSION_KEPT_BYTES`) is the garbage of decoding 600 MiB of lines,
    not kept state (at most 3 MiB), and a lower bound changed nothing measured. The owner reviews
    this departure from the pre-set rule.
13. A child in a process group of its own outlives every stop step on Unix; `codex-acp`'s own
    `git` children end only with the group's `SIGTERM`, so the group stop is needed and
    suffices. After a sidecar crash the core ends a surviving agent's group in about 330 ms.
14. The login probe reads `env -0`, keeps a value with a newline whole and its limits all or
    nothing, and costs 0.1 ms; on Linux one variable over 131,072 B makes the probe fail, and the
    app's own environment is kept.
15. On the Windows runner a `.cmd` cannot be spawned without a shell, a shim answers through
    `cmd.exe` and `taskkill /T /F` ends its tree, and the lookup prefers the `.cmd`; the found
    path carries `PATHEXT`'s case, so Windows paths are compared without case.

E7 measured the listed rows at scale: replacing 5,000 rows over 50 folders takes 135 ms, a
folder's list 0.34 ms and a title search 0.37 ms (3.0 ms when all 5,000 match).

## Spec changes recorded here

- **The budget pass** (`e2a70cd7945f2da25bfd872d31389be6e50bf014`,
  `a7d7f7eb77e30cb42d8c7466a4fcc18d11c5d062`). The merged lanes' first chunk was 174,776 B, over
  the 173,880 B cap, though each lane but P6-T11 met it alone. The hidden-character check dropped
  its run-time ranges fallback (247 B; the fallback stays exported for its test), and the build
  maps the Markdown pipeline's structured-clone polyfill to the native `structuredClone`
  (1,144 B): every call passes one argument, where the polyfill defers to the native function
  anyway, and every target web view has it. That is a build alias, not a lazy move, so no budget
  changed. The first chunk then measured 173,385 B.
- **Masking at any length** (`e4614b18deb84a07efaf523c2518e3144e752452`). `maskSecrets` masks
  inputs up to 1,048,576 characters exactly as before; a longer input is masked as two heads of
  it, one shorter by a margin, and only the text both agree on is kept, then `…`, as the
  connection already did for the standard error tail. A word still unmasked at the cut can show
  its prefix (see Known limits).
- **P6-T02's rulings** (spec "Amendments from P6-T02"): masking through two linear token shapes,
  output-equal to the spec's shapes on 10,000 seeded strings and under 500 ms on a hostile
  262,144-character input, where the literal shapes took about 15 s; the additive `StdioOptions`
  in the otherwise frozen `stdio.ts`; and the interface's optional `agent`, `agentSessionId`,
  `listed` and `agentId` fields, where `undefined` is the default agent.
- **The final review's amendments**, 1 to 17 in the spec: `canAllowOnce` and no one-time approval
  answered with an `allow_always` option; permission option ids capped; kept strings copied; diffs
  byte-exact; a tool card that fits one event; `TEXT.promptTooLarge`; current ids exact, never
  cut; agent-keyed lookups by own key; quitting that stops every agent at once; the login probe's
  `PATH` first and the rest drained; a terminal launch keeping its own values; no bare name on
  Windows; `agents.json` checked on load; other agents' starting environment copied before the
  default agent's library loads; one bound for closed histories; and programs kept in the form the
  owner picked, with consent keyed on the canonical path.

## Gates

Run on `lane/p6-int` after every lane, both integration passes, the fix wave and the merge of
`main`'s post-0.8.0 fixes (`c5a9c25`), with the visual lane's last fixes merged after (`93c1794`).

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | Pass in 393.0 s at `6701c3b`: 1,401 Rust tests run, 1,401 passed, 52 skipped; UI and sidecar suites pass; line coverage floors hold (`app/src-tauri` 81.8% after the second integration pass, from 79.96% before it) |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | Pass |
| `cargo xtask linux` (a Linux container) | Pass in 876.7 s at `c5a9c25`: 1,404 tests run, 1,404 passed, 52 skipped; the first run filled the container disk and the second found two budget tests over 120 s under coverage, a quadratic step in `splitText` (fixed, 130 s to 0.7 s) |
| CI on macOS, Windows and Linux | `ci/p6-int-6701c3b` found a timing margin on macOS and a stale lsp cache step (fixed on `main`); later runs found two more hosted-runner timing margins on macOS and three on Windows (harness fixes `37bf04e`, `a77ff29`, `530b8d7`). `ci/p6-int-5aadfbe` passes on macOS, Windows and Linux, with the language servers job. |
| Release workflow publishes "Peroun 0.9.0", with the installer sizes | Published with 9 files: aarch64 dmg 9,426,648 B, x64 dmg 10,040,254 B, setup.exe 7,620,291 B, msi 10,964,992 B, portable zip 11,013,077 B, deb 12,235,338 B, rpm 12,239,628 B, AppImage 89,840,120 B; the tap and the bucket point at 0.9.0. |
| Product-name sweep of `app/ui/src`, `sidecar/src` and `app/src-tauri/src` | Pass: no line added since 0.8.0 names a product in text a person reads; the hits are identifiers (the default backend's module and field names, its session kind) |

## Bundle

`cd app/ui && npx vite build` in each tree, then `gzip.compress(data, 9)` in `python3 -I` on each
built file. The gate's bundle step was replayed separately with the repository's own `xtask::budget`
functions (`required_lazy_budgets`, `measure`, `check`, `check_lazy`) after the same `vite build
app/ui --outDir target/ui-dist --emptyOutDir` that `cargo xtask check` runs; there is still no
`cargo xtask` subcommand for the bundle step alone, so a scratch binary outside the repository
called the budget functions, as in Plan 5.

| Part | Budget | 0.8.0 (`v0.8.0`) | 0.9.0 head `6701c3b` | Change from 0.8.0 |
| --- | --- | --- | --- | --- |
| Initial JavaScript | 170 KiB gate; plan cap 173,880 B | 172,720 B | 173,594 B (gate's measure 173,832 B, 169.8 KB; gzip -9 in the gate's out dir 173,590 B) | +874 B |
| Initial CSS | 20 KiB | 9,523 B | 9,564 B (gate 9,574 B, 9.3 KB) | +41 B |
| `PlanCard` (P6-T02 move) | 2 KiB | in the first chunk | 597 B | moved |
| `HooksItem` (P6-T02 move) | 2 KiB | in the first chunk | 625 B | moved |
| `AgentSettings` | 4 KiB | new | 3,192 B, plus 518 B CSS (`agent-settings`) | new |
| `AgentPlan` | 2 KiB | new | 461 B | new |
| `SignInCard` | 2 KiB | new | 639 B | new |
| `AgentOptions` | 3 KiB | new | 593 B | new |
| `ListedSession` | 2 KiB | new | 610 B | new |
| `agentsShared` | 2 KiB | new | not built (see concerns) | new budget |
| New lazy CSS `chat` | none (CSS) | new | 638 B | new |

Other chunks that changed by more than a few bytes (not in the task's list): `SessionMenu` 1,833 →
2,379 B (+546, of 4 KiB); `NewSessionDialog` 2,245 → 2,594 B (+349, of 3 KiB, 478 B left);
`SettingsView` 2,799 → 2,879 B (+80, of 3 KiB, 193 B left); `viewerShared` seven files 6,359 B → six
files 5,649 B (−710, of 8 KiB; the split changed); `dropping` −27 B, `QuickOpen` −21 B, `ViewerView`
−20 B, `editorLanguage` −19 B, `CodeView` −18 B; every other chunk within ±15 B. `editorLibrary`
120,714 B (gate: 117.9 of 118 KB, unchanged). All built files together: 1,097,753 B (0.8.0),
1,106,575 B (0.9.0 head), +8,822 B.

Checks:

| Check | Figures | Result |
| --- | --- | --- |
| Initial JS within 1,536 B over 0.8.0 after P6-T02's moves (M1's moved build 172,344 B, spec and `s8-acp-probe.md`) | 173,594 − 172,344 = 1,250 B | Pass, 286 B headroom |
| Under the binding plan cap 173,880 B | 173,594 B (173,590 B in the gate's out dir) | Pass, 286 B headroom (48 B by the gate's own flate2 measure, 173,832 B) |
| Initial JS against the 0.8.0 build as built here | 173,594 − 172,720 = +874 B | Within 1,536 B |
| Gate: initial chunks under 170 KB JS / 20 KB CSS | 169.8 KB and 9.3 KB by the gate's measure | Pass (248 B under 174,080 B) |
| Gate: no lazy chunk without a budget, none over its budget, none loading up front | `check_lazy` returned Ok over all 61 budgets; 60 built, `agentsShared` reported "not built" | Pass |
| The 0.8.0 tag against Plan 5's record | 172,720 B initial JS, as recorded for `826321d` | Same |

## Binary

`cargo build --release -p peroun --features tauri/custom-protocol` with each tree's own UI build, as
in Plans 4 and 5. Only file sizes were read; no binary was run.

| Build | `target/release/peroun` | Change | Build time |
| --- | --- | --- | --- |
| 0.8.0 (`v0.8.0`, `f5788de`) | 14,160,976 B | — (Plan 5's record for `826321d`: 14,160,960 B) | 283 s (cold target dir) |
| 0.9.0 head (`6701c3b`) | 14,557,984 B | +397,008 B (+0.38 MiB, +2.8 %) | 244 s (cold target dir) |

Where the growth goes (estimates):

| Part | 0.8.0 | 0.9.0 | Change | How measured |
| --- | --- | --- | --- | --- |
| Embedded interface (all `dist` files, brotli quality 9 as the framework embeds them in release) | 1,134,195 B | 1,142,287 B | +8,092 B | `brotli -q 9` per file, summed; raw `dist` 4,104,047 → 4,125,212 B |
| `peroun-agents` machine code | — | 28,064–79,408 B | new | estimate, see below |
| The rest (the agent host, history, settings, consent and event code in the app crate, about 2,340 lines added there since 0.8.0, and the other crates' changes, with their unwind tables and constants) | | | about +310–361 KB | remainder |

The share of `peroun-agents` is an estimate, made as the Plan 5 lane did: `cargo bloat` is not
installed (nothing was installed). A third release build with `CARGO_PROFILE_RELEASE_STRIP=false`
(18,336,984 B unstripped, 260 s, in a scratch target dir since deleted) was read with `nm -n -m`,
and each `__text` symbol's size taken as the distance to the next symbol. The low figure counts
symbols whose v0-mangled path starts in the crate; the high figure counts every symbol that names
the crate anywhere, including generic code instantiated over its types by the app crate. With LTO
and one codegen unit, code inlined into the app crate's callers is not counted, and unwind tables
and constants are left out. So `peroun-agents` is roughly 28–79 KB of the 10,474,872 B `__text`
section (0.27–0.76 %), about 0.2–0.5 % of the shipped binary. The crate embeds no files (no
`include_bytes!`/`include_str!`; the agent table is Rust constants), and `Cargo.lock` gains no
third-party crate since 0.8.0 (only `peroun-agents`). For reference in the same build: `peroun-lsp`
110,400–237,412 B, `peroun-edit` 15,272–17,956 B, `peroun-paths` 20,232–39,704 B, the app crate
(`peroun_lib`) 893,760 B first-crate. Installer sizes come from the release workflow, not this lane.

## Agents

The agent table as it landed (`crates/peroun-agents/src/rows.rs`), with what P6-S1's E1 recorded
on macOS and in the Linux container (the same on both). The pins are the newest releases at least
14 days old on 2026-12-26. The probe installed each program into its own folder under `/tmp`
(`npm install --prefix <folder> -E …`, `uv tool install` with every `uv` folder there); the
commands below are the global forms the hints stand for. The app names only the tool, `npm` or
`uv`, never a package (Decision 53).

| Command | Pinned | Install command | Licence | Protocol | Loads | Lists | Resumes | Closes | Sign-in at `session/new` | Rule |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `codex-acp` | 2.14.1 | `npm install -g -E @agentclientprotocol/codex-acp@2.14.1` | Apache-2.0 | 1 | yes | yes | yes | yes | `-32000`; two methods, each with a button | lands |
| `gemini --acp` | 0.73.0 | `npm install -g -E @google/gemini-cli@0.73.0` | Apache-2.0 | 1 | yes | no | no | yes | `-32000`; four methods | lands |
| `copilot --acp --stdio` | 1.0.125 | `npm install -g -E @github/copilot@1.0.125` | proprietary: its licence allows installing and running it; Peroun does not redistribute it | 1 | yes | yes | no | yes | `-32000`; one terminal method | lands |
| `opencode acp` | 1.19.6 | `npm install -g -E opencode-ai@1.19.6` | MIT | 1 | yes | yes | yes | yes | none needed: the session opens, with model and mode options | lands; it listens on `127.0.0.1:4096` (a P2-T16 row) |
| `qwen --acp` | 0.29.10 | `npm install -g -E @qwen-code/qwen-code@0.29.10` | Apache-2.0 | 1 | yes | yes | yes | no | `-32000`; one terminal method | lands |
| `vibe-acp` | 3.2.3 | `uv tool install --no-config mistral-vibe==3.2.3` | Apache-2.0 | 1 | yes | yes | yes | yes | `-32000`; one method with a button | lands |
| `kimi acp` | 2.10.0 | `npm install -g -E @moonshot-ai/kimi-code@2.10.0` | MIT | 1 | yes | yes | yes | yes | `-32000`; one terminal method | lands, with the `npm` hint |
| `goose acp` | 1.63.0 | its makers' install script, `download_cli.sh` of release 1.63.0, with `CONFIGURE=false` | Apache-2.0 | 1 | yes | yes | no | yes | `-32603` "Internal error" until its own configuration has run in a terminal | stopped: not the sign-in error, so Peroun would end the session with an error; Plan 6b |

No program sent anything but protocol messages on its standard output, none sent a request to
the client, and none sent the unstable `models` field. Every row exits at the end of its input;
`codex-acp`'s own `git` children end with its group. With each program's own opt-outs set,
`codex-acp` and `opencode` still reached the network at start by themselves, and `goose` did on
macOS.

## Cross-lane tests

`app/src-tauri/tests/agents_end_to_end.rs` (`fe37d54`), with a fake sidecar that logs each
request, a fake consent, a host on that sidecar, agent settings on a temporary folder and an
index on a temporary file; each test calls the function its command calls. All three pass, and no
composition bug turned up:

- `refresh_needs_consent_end_to_end`: "Cancel" asks once, answers "The agent was not started" and
  sends no listing; "Start" sends one listing and the rows land.
- `closed_without_consent_lists_nothing`: a closed session of an agent without consent lists
  nothing and asks nothing; with consent its close lists once and the rows land. It starts the
  machine's login shell for the search path (capped at 5 s).
- `removing_a_custom_agent_removes_its_rows`: only that agent's rows go, and its id then resolves
  as unknown.

Removing the consent check in `after_event_with` made the second test fail, as it should.

## Browser checks

On the demo build served on `127.0.0.1`, headlessly in the test browser driver, from
`lane/p6-v` (`c3123bf` scenes, `e26d3b3` and `767cded` fixes): the 9 new scenes plus `chat`,
`live`, `settings` and `editor`, in light and dark, at 1280×800, 900×700 and 1280×1200.

- 78 of 78 states pass: no page scroll, `.app` fills the window, no element past its box in
  `agent-options`, `agent-settings` and `new-session-agent`, no text cut, no console errors.
- Fresh loads of the empty app, `live` and `chat` fetch none of `AgentSettings`, `AgentPlan`,
  `SignInCard`, `AgentOptions`, `ListedSession` or `agentsShared`.
- No request leaves the app's origin while each new scene is open, nor during "Sign in" and "Try
  again", picking a mode and an option, "Check" and "Read sessions", "Resume" and "Show output".
- Fixed in one wave and shot again: unstyled sign-in and "Show output" buttons, the resume
  panel's button touching its hint, and an undersized in-progress plan mark.
- Accepted: the modes menu and the options menu cannot be open together (opening one closes the
  other); `agent-error` closes a running session in its step, since a session closed at load has
  no tab to restore; the permission card for an edit shows the file path only, as the task says.

## Final review

Four reviews of the merged lanes on `lane/p6-int` (`55453971da8e913ece9d2d10ecce8b1657808d68`,
after the first integration pass): the sidecar, the core, the UI, and a security sweep across
all of them. Findings that needed a measurement were measured in scratch builds outside the
repository; no app binary ran.

| Area | Verdict | Findings |
| --- | --- | --- |
| Sidecar | Ready with fixes: 2 Important, 6 Minor | "Allow once" answered an agent's `allow_always` option when it offered no one-time approval, so the agent remembered the action; quitting waited for in-flight requests before any session began to stop; then a dead constant, agent text keeping control characters, a prompt over the write cap ending the session as "The agent stopped reading", a failed start losing the agent's standard error, current ids cut instead of left out, and a tool card too large as JSON whose updates and result still went out |
| Core | Ready with fixes: 1 Important, 10 Minor | Chosen and custom programs were kept and launched by their link target, so a package upgrade broke them; then a login environment over about 1 MiB losing the merged `PATH`, a `PATH` read once per run, an unreadable `agents.json` overwritten, hand-edited values unchecked, a bare name found on Windows, an after-close refresh probing the shell during quit, closed histories never freed, a terminal launch's values overridden by the profile, two dialogs for two first starts of one program, and stub leftovers |
| UI | Not ready: 1 Critical, 4 Important, 11 Minor | A plan entry whose status was a prototype key such as `toString` blanked the whole app, and a reload replayed it; "Open a recent session" opened a listed row as a broken transcript; "Resume" did nothing for a closed session still in Live; "Refresh agent sessions…" used a stale agent list; an agent's error output skipped the hidden-character marks; then missing badges and marks, "Check" leaving out "Closes sessions", a second process on Resume before `ready`, rewind and fork offered on a replay, the mode and options menus' gating, Edit losing argument quoting, no refresh progress, dead code, and Settings-only styles in the first chunk |
| Security | Ready with fixes: 1 Important, 6 Minor | Cut strings kept their whole source message alive (200 open calls with 4 MB titles kept 804 MB), so the per-session memory bound did not hold; then the large login environment, other agents inheriting the default agent's library marker variable, an unused Windows dependency with start times read through PowerShell, the oversized prompt, a Windows agent that exits by itself leaving its children, and `agents.json` not checked on load |

The controller's rulings, in one fix wave of three lanes (sidecar, core, UI): fix every Critical
and Important, and the Minors that are small and safe; agent-keyed lookups by own key only, in
the sidecar and the web view, falling back to the default; never answer a one-time approval with
an `allow_always` option, and offer only the kinds the request carries; `closeAll` at once at
quit, with listings, checks and starting sessions tracked and stopped the same way; every kept
string a real copy, with a heap test; programs kept in the form the owner picked, consent keyed
on the canonical path; and the first chunk within 173,880 B.

Results:

- **Sidecar**: `ef3f787e17095c9afa98ec7b76d57d55ef48c93d` to
  `3fe2f26517b34ade7bae6bc43152ee75cb21671c`, six commits, merged at
  `19b38b35bfddad33e0edd93823f7a537da0f1ceb`. Ready on re-review; two Minors carried (a dead
  constant pinned by a blind test, the standard error of a failed start), and the re-review's
  new Minor, a tool card's escaped room, was fixed in the second integration pass
  (`aa07e125cc634c3bbc303449855370e3fde3fc54`).
- **Core**: `d7d1402eeb4f2ffce8e9dbbd53ba3beb66ecb105` to
  `c877e2b259f72d2db8c19f1819b22e452561b382`, eight commits, merged at
  `7e4f5c95fbba50d3d60f6e97fa91a60ab6814e97`. Ready on re-review, with two new Minors (see
  Follow-ups); stub leftovers and the Windows start times left with their reasons.
- **UI**: `a26e8c48bdb52d3a6c4308a4364a4006adb6dd70` to
  `2ce01e3bd90b1dc13c61affea657875126fbbad8`, seven commits, merged at
  `3d203f19f642800e9a8317a43da50e43e927bf6e`. Ready on re-review, with Minors 13 and parts of 14
  and 15 open, each needing a contract change; the "Allow once" half it could not reach without
  one was done in the second integration pass (`f6a27384e3e8569ac608bee68e64244de61d4fc9`). The
  first chunk measured 173,571 B at the re-review.
- **Security**: its findings were fixed in the sidecar and core lanes; the Windows start times
  and the Windows agent that exits by itself are known limits.
- The spec records every ruling under "Amendments from the final review", 1 to 17
  (`6701c3b09e434002a8747654a44b6f632bf9e87f`).

## Manual checks added

An "Other agents (0.9.0)" list for [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md),
in that file's form, for macOS, Windows and Linux in a release build, with the table programs the
owner installed on the owner's own accounts: each program's consent dialog, "Cancel" and a second
start that asks nothing; a session with a prompt and the agent's command in the tooltip, status
strip and badge; a tool call with a diff and a plan; a permission answered each way, and no
"Allow once" where the agent offers none; interrupt, and the 10 s end of an agent that does not
stop; a mode and a model or option change; closing the tab with no process left in the system's
process list; an agent that asks to sign in, through "Sign in" and through its own command in a
terminal; "Read sessions" and resuming a listed session, then focusing it; a custom agent with an
argument that holds a space, through Edit and Save; quitting with two agents running, with no
process left; every row of "Other providers probe (P6-S1)" again on 0.9.0; and About Peroun shows
0.9.0. P6-S1's own rows (E8: the consent dialog's wording, focus and keys on each system, the
custom agent and file dialogs, a real turn with each table program, a `.cmd` agent on Windows, a
launcher-started Peroun seeing a variable exported only in the shell profile, and two
`opencode acp` sessions at once) were already in the file and are not repeated. The steps for
the four that matter most are under [Open: maintainer](#open-maintainer).

## Known limits

- On Windows, ending agent trees at quit or with the sidecar can take a few seconds: the pid
  guard reads each process's start time through PowerShell first (the workspace forbids unsafe
  code, so no direct system call).
- Only the titles of listed sessions are searched; their prompts and files are not, and no
  transcript shows without starting the agent.
- Listings refresh only on the owner's action ("Read sessions", "Refresh agent sessions") and
  after one of the agent's sessions closes; never at start or on a timer.
- Opening a listed session starts the agent: its history opens only by resuming it.
- Agents get no file system, terminal or elicitation from Peroun, and no rewind, fork, background
  tasks, plugins or MCP status; their MCP servers are their own.
- One process per session, and at most 16 agent programs at once, sessions, listings and checks
  together.
- A child an agent starts in a new process group of its own may outlive a stop on Unix (P6-S1's
  E5).
- On Windows an agent that exits by itself leaves the processes it started running: the tree
  cannot be found from a parent that is gone, and the core forgets the pid. A job object is
  Plan 6b's.
- On Windows the start time that guards a recorded pid is read through PowerShell, which a cold
  start can take 1 to 3 s to run; when the sidecar has already exited at quit, the app can exit
  before `taskkill` is sent. The tree kill on a stop covers the usual case.
- A `.cmd` or `.bat` agent whose path or arguments hold shell syntax (`" & | < > ^ % ! ( )`, a
  line break or a trailing backslash) is refused on Windows, with the line about choosing its
  `.exe`.
- Models through the protocol's unstable method follow its changes by hand.
- On Unix the login shell's environment is read once at start, so a variable exported later needs
  a restart, and the default agent sees it too; on Linux one variable over 131,072 B makes the
  probe fail, and the app's own environment is used. On Windows the agent sees the app's
  environment.
- A login probe that started just before a quit can outlive the app until the shell profile
  finishes.
- An update installed in place at the same canonical path keeps its consent.
- The start dialog's "Program:" line, the canonical target, is not checked for hidden characters
  or, on Windows, a network location; the program the owner picked is.
- An index rebuilt because it was damaged loses the listed rows until the next refresh.
- An agent's error output is masked, but a secret held in no variable and of no listed shape still
  shows, and a path equal to a variable, such as the home folder, shows as `…`. Past 1,048,576
  characters, a word still unmasked at the cut can show its prefix.
- A flooding agent's state reaches the chat up to one budget period late.
- A replay's peak memory in the sidecar is about twice the kept bound (304 to 313 MiB on macOS for
  the 3 MiB replay against `MAX_SESSION_KEPT_BYTES` of 148.25 MiB): the garbage of decoding, not
  kept state (P6-S1's ruling 12).
- A `node` that needs a loader variable to start cannot run the sidecar.
- A failed start shows the agent's reason without its standard error.
- Editing a custom agent rebuilds its arguments from the shown command line, so an argument that
  holds a double quote or is empty does not survive Edit then Save unchanged.
- A refresh shows nothing while it runs (up to 75 s), then reports "`<command>`: N sessions".
- The core's 2 s kill at quit is shorter than the sidecar's stop steps (up to 3 s); it stays the
  backstop.
- On a web view reload, until the live list arrives, an agent's replayed messages can offer
  rewind and fork; a click fails with a notice.
- `goose acp` is not in the table (P6-S1's ruling 5); the owner can add it as a custom agent once
  configured. Plan 6b (P6-T14) also holds agents' own history files, the protocol's file system
  and terminal methods, elicitation, terminal sign-in and logging out, Peroun's MCP servers for
  agents, more folders per session, titles from the agent, deleting agents' sessions, and
  subagent sessions and compaction notices as their own items.

## Process notes

- No lane or pass reported a commit that skipped the hooks; test authors in sparse trees are the
  only exception the protocol allows.
- Three accepted departures from the frozen files, each ruled when it came: `stdio.ts` gained the
  additive `StdioOptions` (P6-T02) and calls `closeAll` before it waits for pending requests (the
  fix wave); `crates/peroun-agents/clippy.toml` raises the type-complexity threshold to 300 for
  the frozen smoke test, which no lane may lean on.
- Two lanes could not finish clean inside their files: P6-T09 needed `Launch` exported from the
  frozen crate root and a stub list updated, and P6-T11's first chunk was 87 B over the cap. The
  integration pass fixed both; the stub checks that the lanes made real were retired as a
  test-contract update, which only the controller makes.
- The full gate on the merged lanes first failed on coverage (`app/src-tauri` at 79.96 %) and,
  on Linux, on two budget tests that took about 170 s each under coverage. The second
  integration pass found the cause, a quadratic split of long text pieces, and raised the core's
  coverage to 81.78 %.
- On `main`, the language servers' CI job went red when a cache restored `target/lsp-servers/`
  without its program links; CI now installs them fresh
  (`f620fe627464ee32fce198198aeea2a36f644c7b`).
  A notebook range test raced a fake list's subscribe effect and was fixed in its harness
  (`163e4cc2378ea4fe415d542b4d310beebcfb2010`); the pattern to watch is a test that drives a mock
  right after `findBy`, before passive effects run.
- P6-S1's Windows answers came from branches pushed for the hosted runner (`ci/p6-s1-*`); the
  merged lanes' Windows-only tests run there too.

## Follow-ups

One line each, from the reviews, the lanes and the gates; P6-T14 holds the Plan 6b scope.

- Check the canonical target too (`program_refusal` in `ensure_consent` and `picked_program`), so
  the "Program:" line is held to the same rule as the picked path (core re-review, A).
- Give a start that waited for another start's dialog the first start's error, not "The agent was
  not started" (core re-review, B).
- Carry an agent's standard error in a failed start's error, so it shows as for a session that
  ends (sidecar 6; a cross-lane interface change).
- Let `AgentInfo` carry a custom agent's arguments as a list, so Edit keeps them word for word
  (UI 13).
- Say "Reading sessions…" while a refresh runs, with the blind test that pins an empty status
  line changed by a test-contract update (UI 14).
- Drop the dead "Not available yet" constants and stubs, and `grouping.ts`'s `listedSessions`,
  with the blind tests that pin them (sidecar 3, core 11, UI 15).
- Read Windows start times without PowerShell, or drop the unused `windows-sys` dependency; then
  raise the core's quit kill above the sidecar's stop steps (security 4).
- End a Windows agent's tree through a job object, so one that exits by itself leaves nothing
  (security 6; Plan 6b).
- Give the fake sidecar's `agent/listSessions` answer its `supported` field, so the host's refresh
  test can take the full path.
- Cover `NativeConsent`, the program and custom agent dialogs and the refresh's login-shell probe
  with tests that need no native dialog or real shell; today only P2-T16 rows check them.
- Offer no rewind or fork for an agent's replay before the live list arrives after a reload.
- Fix the existing type errors that `npx tsc -p app/ui/tsconfig.node.json` reports in
  `vite.config.ts` (not a gate today).
- Weigh the protocol library again behind `acp/connection.ts` once its releases settle (P6-S1's
  ruling 3).
- The first chunk is near the plan's cap (see Bundle): the next feature in it needs room made
  first.

## Open: maintainer

None of these has been done; each needs a person at a real desktop with a release build of 0.9.0
and the owner's own accounts.

1. **Consent and a real turn.** Install one table program with the command in [Agents](#agents)
   and sign in to it with its own command. In Peroun, New session → Agent → its command, in a
   scratch repository: the consent dialog names the command and "Program:"; press "Start". Ask
   for a small edit: the tool card shows the diff, the permission card asks, "Allow once" lets
   it through. Close the tab: `pgrep -fl <command>` prints nothing.
2. **Sign-in.** With an agent signed out, start a session: the sign-in card shows its methods.
   Press "Sign in" (or run the agent's own command in a terminal for a terminal method), then
   "Try again": the session opens.
3. **Listed sessions.** Settings → Agents → "Read sessions" for an agent that lists them: its
   sessions appear in the sidebar with its badge. Open one and press "Resume": the agent replays
   it into the chat.
4. **Quit with agents running.** Start two agents in two tabs and quit Peroun: no process of
   either is left (`pgrep -fl` on macOS and Linux, Task Manager on Windows, where a `.cmd` agent
   installed with `npm` must leave no `node`).
5. **The owner's review of P6-S1's ruling 12**: `MAX_PERIOD_TOOL_STATE_BYTES` kept at 32 MiB
   against the letter of the pre-set rule, with the replay's peak memory recorded as a known
   limit.
