# Plan 2d verification (feedback pass)

- Date: 2026-12-24
- Machine: macOS 26.7, Apple silicon; Linux checks in Docker (colima, arm64); Windows compile and
  clippy through the x86_64-pc-windows-gnu target in Docker
- Commit range: the 0.4.1 release commit (`0c0dcbc`) through the 0.4.2 release commit on `main`
- Spec: [2026-12-24-feedback-pass.md](../specs/2026-12-24-feedback-pass.md); plan:
  [plan-2d-feedback.md](../plans/plan-2d-feedback.md)
- No screenshots and no browser checks in this release, by the owner's rule.

## Quality gate

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | pass, all steps (215 s, including coverage and the bundle budget) |
| `cargo xtask linux` (Debian bookworm container) | pass, all steps (257 s; 392 Rust tests passed, the UI and sidecar suites as on macOS) |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | pass (5 s; compile and clippy only, incremental) |
| Rust tests (nextest) | 395 passed, 24 skipped (the ignored end-to-end probes and slow tests) |
| UI tests (Vitest) | 413 passed (104 files) |
| Sidecar tests (Vitest) | 212 passed (32 files) |

`list_during_long_sync_returns_within_50ms`, which hit its 120 s limit under heavy load during the
lanes, passed in both macOS runs (65 s each, the test run and the coverage run) and in 3 s on
Linux.

Bundle budget (production build of `index.html`, gzip level 9 as the gate measures it):

| Chunk | 0.4.0 | 0.4.2 | Budget |
| --- | --- | --- | --- |
| Initial JavaScript | 167.0 KiB | 164.1 KiB (−2.9) | 170 KiB |
| CSS | 7.3 KiB | 7.7 KiB (+0.4) | 20 KiB |
| Terminal (xterm) | lazy, about 80 KiB | lazy, 79.6 KiB | not counted |
| Other lazy chunks | about 1.5 KiB | 1.5 KiB (two plugin chunks and the terminal fit addon) | not counted |

The command-line `gzip -9` gives 163.9 KiB and 7.7 KiB for the same files. The room came from
parsing GFM without its stringify half (P2-T41); streaming, the open-time values, the context bar
and the drag spent part of it.

## Streaming root cause

While a reply streams, the agent sends one assistant message per content block, all with the same
message id, and the 0.4.0 chat reducer replaced the reply with each one, marked it finished and
then ignored every later text delta for that id, so text appeared only as each block completed.
Thinking deltas were not mapped at all, so thinking never streamed; the sidecar now merges the
per-block messages, tags each delta with its block and maps thinking deltas (P2-T40).

## End-to-end checks

Both probes ran on this machine with the sidecar and `peroun-key` built first. The first set
runs the real sidecar and the installed agent under a gateway connection profile whose address is
a local fake gateway; the fake answers every request with 401, so no model runs and no token is
spent, and it records only the request line, the beta headers and a few body fields:

```sh
cargo nextest run -p peroun --run-ignored only --test e2e_agent --no-capture \
  -E 'test(/^gateway_/) | test(=no_model_request_before_first_prompt) |
      test(=values_known_before_first_prompt)'
```

13 of 13 passed (100 s). The second probe sends one short prompt through the user's own agent
settings (a few tokens):

```sh
cargo nextest run -p peroun --run-ignored only --test e2e_agent --no-capture \
  -E 'test(=replies_stream_before_they_complete)'
```

It passed (7 s). The results that matter for this plan:

| Check | Result |
| --- | --- |
| Values known before the first prompt | pass: the model list arrives with a current model and the settings mode arrives with a mode, and no request reaches the gateway in the next 3 s |
| No model request before the first prompt | pass, as in 0.4.0 |
| Replies stream before they complete | pass: three text deltas arrived before the first assistant message that holds text |
| Model, effort and profile default (four checks) | pass, as in 0.4.0 |
| Profile isolation (the seven earlier gateway checks) | pass: only the profile's key is sent, no settings reach a command line, no other provider host is reached |

## Product-name sweep

`rg -n 'Claude|Opus|Sonnet|Haiku' app/ui/src sidecar/src app/src-tauri/src` after the sweep finds
no text a person sees. The remaining hits are of these kinds:

- Identifiers: the sidecar's backend factory (`createClaudeBackend`), the SDK option that names the
  agent's executable (`pathToClaudeCodeExecutable`) and a resume error variant (`ClaudeNotFound`).
- Environment-variable names: a case variant of the agent's session variables in the guard's
  test (`Claude_Code_Sse_Port`).

A case-insensitive look adds the agent's binary name (`claude`), the stored connection kinds
(`anthropicApiKey`, `bedrock`, `vertex`) and the stored tier keys (`opus`, `sonnet`, `haiku`),
whose labels are generic ("API key", "Cloud model service (project and region)", "Large tier
model"). Swept in this task: the demo's model rows ("Large model", "Medium model", "Small model",
with a resolved model on the default row so no demo screen reads "Default"), two code comments,
`AGENTS.md` and `CONTEXT.md`, and one changelog line that named an environment variable.

## Tasks

| Id | Task | Status |
| --- | --- | --- |
| P2-T38 | Model and effort before the first message | done |
| P2-T39 | Exact values instead of Default | done |
| P2-T40 | Streaming replies | done |
| P2-T41 | Drag sessions across splits | done |
| P2-T42 | Token and context window bar | done |
| P2-T43 | Groups collapsed by default | done |
| P2-T44 | Hidden repositories hint | done |
| P2-T45 | Other sessions group | done |
| P2-T46 | Verification and 0.4.2 | done with this document |

Every feature task followed the blind-test protocol, in three lanes (A: P2-T40, T38, T39, T42;
B: P2-T41; C: P2-T43 to T45), each reviewed and re-reviewed until approved. The Windows runtime work
(P7-T03) merged in the same range; its manual terminal check moved to P7-T04.

## Manual checks

Added to [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md) as "Feedback pass (0.4.2)",
for a person on a real desktop: the values shown before the first prompt in a session that uses
the agent's own settings; streaming text and the thinking preview in a long reply; dragging tabs
within and across panes and onto an edge in the macOS, Windows and Linux webviews;
Alt+Shift+Left and Right with a screen reader announcing the move; the context bar after the first
reply and gold near the limit; groups collapsed at first start; "Other sessions" last.

## Known limits

- Until the agent's first report, the mode, model and effort shown at open are local guesses from
  the settings files and the profile; the agent's report replaces them.
- When the agent gives its default model row no resolved model, the model pill shows the row's own
  name, such as "Default (recommended)". The open model menu can hold two items with the same name,
  told apart only by their description.
- The context bar is absent until the first result reports the context window, and hidden again
  after a model change until the next result.
- A failed attempt's partial reply can stay in the chat after a retry.
- The host's history keeps every per-block assistant message and every context-usage report, so a
  long session's history grows faster than its visible chat.
- Two groups both read "Other sessions" when a folder has that name, and "Show Other sessions"
  then appears twice, in the sidebar and in Settings.
- Two repositories with the same folder name still share a sidebar group.
- On Windows, a terminal program's exit is reported about 2 s late, and of two environment
  variables whose names differ only in case, an arbitrary one wins.
- The Windows terminal has not yet been checked by hand (P7-T04).
- The spelling checker allows the word `Hel` everywhere, wider than the streamed text fragments in
  a few tests that need it.
- The sidecar's test suite has no suite-wide guard that keeps every test away from the real agent
  settings; each settings test injects its own reader.
