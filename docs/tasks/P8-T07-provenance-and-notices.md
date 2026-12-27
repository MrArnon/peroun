---
id: P8-T07
title: "Provenance and notices"
plan: plan-8-agent-configuration
status: planned
depends_on: [P8-T02]
test_commit: null
feat_commit: null
---

# P8-T07: Provenance and notices

Lane D. Plan: `docs/plans/plan-8-agent-configuration.md`; spec Sections 3 and 9. Which level sets
which key, asked of the agent library's own merge through the sidecar; which categories a write
changed and whether they apply now or after a restart; the open sessions a write reaches, and one
notice to each.

## Files

- Modify: `sidecar/src/claude/config.ts` (below its frozen constants),
  `crates/peroun-config/src/applies.rs`, `app/src-tauri/src/config/{provenance,notice}.rs`, the
  `post_notice` method in `app/src-tauri/src/agent/host.rs`
- Tests: new `sidecar/tests/config-resolve.test.ts` (with a fake `resolve` and the answers in
  `fixtures/config/provenance/`), `crates/peroun-config/tests/applies.rs`,
  `app/src-tauri/tests/config_notice.rs` (with the fake sidecar of the host tests)
- Changelog: `changelog.d/agent-configuration-notices.added.md` ("Open sessions say when a change to
  the agent's configuration needs a restart.")

## Behaviour

- **The sidecar.** `resolveConfig(cwd, deps)` calls `deps.resolve` (the library's `resolveSettings`
  by default, as `readAgentSettings` does) with `{ cwd, settingSources: ["user", "project",
  "local"] }`, and on `win32` without `readRegistryPolicy` so the library reads the registry policy,
  within `PROVENANCE_TIMEOUT_MS`. From the library's answer, in the shape P8-S1's E3 recorded:
  - `tiers`: per source the library reports (at most `MAX_TIERS`), `source` as the library names it
    (cut to 32 characters), `path` when the source names a file (an absolute path of at most 4,096
    characters, else `null`), and `keys`: the dotted paths of every leaf the source's settings set,
    objects descended, lists and `hooks.<Event>` as one key, `env.<NAME>` per variable, each at most
    `MAX_KEY_PATH_CHARS` (a longer one is left out), at most `MAX_TIER_KEYS` (the rest left out); no
    value is ever copied;
  - `effective`: `model` (a string by the sidecar's `modelOverride` test, else `null`),
    `defaultMode` after `filterEscalatingDefaultMode` (one of the known modes, else `null`),
    `outputStyle` (at most `MAX_STYLE_NAME_CHARS` characters without control characters, else
    `null`), and `disableAllHooks`, `managedHooksOnly` (`allowManagedHooksOnly`) and
    `managedRulesOnly` (`allowManagedPermissionRulesOnly`) as `true` only when `true`;
  - `error`: `null`, or "The agent's settings could not be read" on a rejection, a throw or a
    time-out, with `tiers` empty.
  `main.ts` already routes `config/resolve` to it (P8-T02).
- **The host's call.** `provenance::resolve(app, cwd)` sends `config/resolve` with an absolute
  canonical `cwd` (else the answer is `TEXT_NOT_KNOWN` without a call), waits up to
  `PROVENANCE_TIMEOUT_MS` plus 2,000 ms, and decodes the answer by the same caps; a sidecar that is
  not running answers an error, which the overview turns into `TEXT_FALLBACK`.
- **Categories.** `changed(old, new)` compares two settings values and answers each category whose
  keys differ, in the order of `Category`: `permissions.*` → Permissions, `env` → Environment,
  `model` → Model, `statusLine` → StatusLine, `outputStyle` → OutputStyle, `hooks` and
  `disableAllHooks` → Hooks, any other key → Other. A Markdown write's category is its kind
  (Instructions, Memory, Agents, Commands, Skills, OutputStyles). `applies(c)` answers `Now` or
  `Restart` by P8-S1's E4 table; a category the table does not settle, and `Other`, answer
  `Restart`.
- **Reach.** `reached(written, live)` answers the keys of the open sessions whose `agentId` is absent
  and whose folder, canonical, is the written folder or inside it, for the local and project levels
  and for memory; every open default-agent session for the user level; none for managed.
- **Notices.** `announce(app, written)` posts to each reached session, through
  `AgentHost::post_notice(key, text)`, `TEXT_NOTICE_RESTART` when any of the write's categories
  needs a restart, else `TEXT_NOTICE_NOW`, with `{list}` the categories' names in lower case joined
  by ", " ("hooks, model"). `post_notice` appends `{ kind: "notice", text }` to the session's
  history as any agent event (so a reloaded webview sees it) and emits it on `agent://event`; an
  unknown or closed key posts nothing.
- **Preview reach.** The `Reach` a preview shows comes from `reached` and `applies`: `sessions` the
  count reached, `restart` the count that would get the restart line, `categories` the names.

## Interfaces

As P8-T02 placed them: `resolveConfig`, `Resolve`, the sidecar's `ConfigProvenance`; `Category`,
`Applies`, `applies`, `changed`; `provenance::resolve`, `notice::{reached, announce}`, `Written`,
`Reach`; `AgentHost::post_notice`; the `TEXT_NOTICE_*` lines.

## Tests

- `resolve_answers_key_paths_only` (`sidecar/tests/config-resolve.test.ts`): for each recorded answer
  in `fixtures/config/provenance/`, the tiers' keys are the expected paths, and the JSON of the
  result holds none of the fixture's values (environment values, rule strings, commands).
- `resolve_caps_hold`: `MAX_TIERS`, `MAX_TIER_KEYS` and `MAX_KEY_PATH_CHARS` at N and N + 1; a path
  that is not absolute becomes `null`.
- `resolve_times_out`: a `resolve` that never settles answers the error after `timeoutMs` (an
  injected 50 ms).
- `resolve_errors_are_reported`: a rejection and a throw.
- `registry_policy_is_read_on_windows`: with `platform: "win32"` no `readRegistryPolicy` is passed;
  with `darwin` and `linux` none is needed.
- `provenance_goes_through_the_sidecar` (`app/src-tauri/tests/config_notice.rs`): the fake sidecar
  logs one `config/resolve` with the canonical folder, and its answer is decoded.
- `provenance_needs_an_absolute_folder`: a relative path sends nothing.
- `changed_categories` (`crates/peroun-config/tests/applies.rs`): one change per category, two at
  once, none.
- `applies_follows_the_probe`: every category answers as P8-S1's table says; `Other` restarts.
- `sessions_reached_by_level_and_folder`: user reaches all default-agent sessions; project and local
  reach those in or under the folder only; a sibling folder with a common prefix is not reached.
- `other_agents_get_no_notice`: an ACP session in the folder is not reached.
- `one_notice_per_session_per_write`: a write with three categories posts one line per session.
- `notice_text_says_restart_or_now`: the two lines, with the categories listed.
- `post_notice_reaches_history_and_webview`: the notice is in the session's history and emitted
  once; an unknown key posts nothing.

## Steps

- [ ] Test author (blind): the tests above, from this file, the spec and the fixtures.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T07): …` and `feat(P8-T07): …`; review; set this task `done`.
