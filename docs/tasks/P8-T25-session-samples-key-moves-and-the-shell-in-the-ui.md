---
id: P8-T25
title: "Session samples, key moves and the shell in the UI"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T24]
test_commit: 66729f6a4fc1b530b0734b646ec50b79c15a0573
feat_commit: 93b7a9c93e8668a5876fb94f5e3769e19b6ccb61
---

# P8-T25: Session samples, key moves and the shell in the UI

Lane F, after P8-T24. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Sections 6,
9 and 12. The test-run panel offers a session's last input as the sample and names the shell in
its result; the Environment form moves the agent's key into a connection profile.

## Files

- Modify: `app/ui/src/config/hooks/TestRun.tsx`, `app/ui/src/config/forms/EnvForm.tsx`,
  `app/ui/src/config/forms/review.tsx` (`Done` gains the save's `warning`, nothing else),
  `app/ui/src/config/hooks.css`
- Tests: new `app/ui/tests/config-samples/**`
- Changelog: none (the core tasks' fragments describe the features)

## Behaviour

- **Sample source.** Above the sample, a "Sample" select (a labelled `<select>`) holds "Recorded"
  and, from `configSampleSessions(hookId)` asked when the panel opens, one option per session by its
  label. Choosing a session calls `configSessionSample(hookId, key)` and puts its `sample` in the
  editable sample field, with its `note` shown under the field when set; an error shows its line
  under the select and the field keeps what it held. "Recorded" fills Plan 8's recorded sample
  again. The owner may edit the sample after either; "Run" sends the field's text as before.
- **The shell.** The result shows "Shell: `<shell>`" (`HookRun.shell`) above the exit code. The
  panel's "This is not a sandbox" line stays on every system.
- **Key move.** In the Environment form, a row whose name is `ANTHROPIC_API_KEY` or
  `ANTHROPIC_AUTH_TOKEN` (exact, on every system; the UI does not offer the action for another
  spelling, such as `anthropic_api_key` on Windows, which the core would accept when called) at a
  writable level shows "Move to a connection profile". It opens an inline field "Profile name" (1 to
  `MAX_PROFILE_NAME_CHARS`
  characters, checked before sending, with the count) and "Review", which calls
  `configMoveKey(itemId, name, profileName)` and opens the review dialog with the preview, its
  warning shown as Plan 8's dialog shows warnings. After the save, a `ConfigSaved.warning` (backups
  that still hold the key) shows as a status line under the form. The value is never read, shown
  or sent by the webview: the row's hidden value stays "Hidden".
- **Refusals.** Any line the core answers (a ruled level, `TEXT_KEY_NOT_STORED`,
  `TEXT_KEY_PROFILE_LEFT`, `TEXT_KEY_IN_BOTH`,
  a refused shell) is shown as the error of the action that asked.

## Interfaces

Copied verbatim from P8-T14 and Plan 8:

```ts
type SampleSession = { key: string; label: string };
type SessionSample = { sample: string; note: string | null };
type HookRun = { code: number | null; timedOut: boolean; ms: number; stdout: string;
  stderr: string; stdoutCut: number; stderrCut: number; outcome: "continues" | "context"
  | "blocks" | "error"; decision: string | null; stillOpen: boolean; shell?: string };
export const configSampleSessions = (hookId: string) => invoke<SampleSession[]>(…);
export const configSessionSample = (hookId: string, sessionKey: string) =>
  invoke<SessionSample>(…);
export const configMoveKey = (itemId: string, name: string, profileName: string) =>
  invoke<Preview>(…);
export const configHookSample = (hookId: string) => invoke<string>(…);          // Plan 8
export const configHookRun = (hookId: string, sample: string) => invoke<HookRun | null>(…);
export const MAX_PROFILE_NAME_CHARS: number;                         // app/ui/src/config/limits.ts
```

## Tests

- `sample_source_lists_sessions`: the select holds "Recorded" and the mocked sessions' labels; with
  none, only "Recorded".
- `choosing_a_session_fills_the_sample`: the field holds the mocked sample; the note shows; "Run"
  sends the field's text.
- `sample_errors_keep_the_recorded_sample`: a rejected `configSessionSample` shows its line and the
  field is unchanged.
- `run_result_names_the_shell`: "Shell: `pwsh.exe`" shows for a mocked result.
- `move_key_offered_on_the_two_entries`: the action shows on the two names only, and not on a
  read-only level.
- `move_key_asks_a_name_and_reviews`: an empty name and one past `MAX_PROFILE_NAME_CHARS` disable
  Review; a valid one calls the wrapper with the item id, the name and the profile name, and opens
  the review dialog with the warning; a saved answer with a `warning` shows it under the form.
- `move_key_never_sends_a_value`: no wrapper call carries anything but those three strings, and
  the row still shows "Hidden".
- `refusals_show_their_line`: a rejected move and a rejected sample each show the core's line.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T25): …` and `feat(P8-T25): …`; review; set this task `done`.
