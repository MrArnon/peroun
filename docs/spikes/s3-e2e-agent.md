# Spike S3: end-to-end agent probe

- Date: 2026-12-22
- Stack: `AgentHost` with the built sidecar (`sidecar/dist/main.js`), SDK
  `@anthropic-ai/claude-agent-sdk` 0.3.353, the installed `claude` 2.1.355, Node.js 26.7.0, all
  found with `peroun_paths` (`with_login_path`, `find_node`, `find_claude`)
- Settings: the user's own (`settingSources` user, project, local), start settings
  `{"model":"haiku"}` merged into any profile settings; `permissionMode` `default` in every start
  except the plan check (`plan`)
- Scratch: a fresh `tempfile` folder per check, each a `git init` repository with a local user
- Probe: `app/src-tauri/tests/e2e_agent.rs`, fixtures in `app/src-tauri/tests/e2e/`. Every test is
  `#[ignore]`. Run with:

```sh
npm run --workspace sidecar build && cargo build -p peroun-secrets \
  && cargo nextest run -p peroun --run-ignored only --test e2e_agent
```

- First run: 9 tests, 7 passed, 2 failed, 23.5 s. Each check finished within its 60 s budget.
- Rerun after the fix in `71067d0` (blank and strip `ANTHROPIC_CUSTOM_HEADERS` for key-helper
  profiles; `settingsDelivery: "initialize"`) and ruling R22: the three gateway checks, 3 passed,
  10.2 s. The other checks were not rerun.

## Results

| Check | Result | Evidence |
| --- | --- | --- |
| start → `ready` | pass | `ready` arrives only with the first prompt (none in the 20 s before it; about 2.9 s after it); `permissionMode` `default` although the user's default is `plan`; model resolved to the user's haiku mapping; 6 MCP servers |
| prompt → `textDelta`, `turnEnd` | pass | 2 `textDelta` events, `turnEnd` with `isError` false, the reply contains the asked word |
| Write → `permissionRequest` → allow once → file exists | pass | 1 `permissionRequest` for `Write` while the file did not exist; `allowOnce`; the file exists after `turnEnd` |
| AskUserQuestion → answer → reply contains it | pass | `questionRequest` answered with the last option; the reply contains it |
| plan mode → `planRequest` → approve | pass | `ready` in `plan`; 1 `planRequest` (about 300 chars) approved; `modeChanged` to `default`; the model then asked for `Write`, which the probe denied; no request cancelled |
| interrupt during `sleep 30` → `turnEnd` within 3 s | pass | `sleep 30` started without a permission request; `interrupt()` 2 s in; `turnEnd` 40 ms later (`isError` true) |
| project hook blocking `BLOCKME` → `promptBlocked` | pass | `promptBlocked` with the probe hook's reason, then `turnEnd`; no assistant output |
| close → `closed` | pass | `closed` with reason `closed by client` |
| resume by `agentSessionId` remembers the file | pass | a new session resumed with the first one's id named the file it had created; the resumed `agentSessionId` equals the original |
| R21 `gateway_profile_never_sends_user_credentials` (R22 wording) | pass (rerun) | 4 `POST /v1/messages`, each with `Authorization` and `x-api-key` equal to the profile's key; 1 `HEAD /api/hello` with no credential (allowed by R22). First run: fail on the old wording, `x-api-key` arrived empty |
| R21 with a credential in custom headers | pass (rerun) | A synthetic `x-api-key` in `ANTHROPIC_CUSTOM_HEADERS` (scratch `.claude/settings.local.json`) no longer reaches the gateway: 4 `POST`s carry only the profile's key. First run: fail, all 4 carried the synthetic key |
| Profile settings stay off the agent's argv | pass (rerun) | 7 `ps` samples while the agent ran: no command line held the gateway address, the helper path or a key. First run (no `settingsDelivery`): the profile's `--settings` was on `claude`'s argv |

The user's own prompt hook (the MCP health gate) did not block any prompt: it exits at once
outside its own folder, and the scratch folders are under the system temp dir. No check was
skipped.

## Findings

1. **Product bug, fixed in `71067d0`: a gateway profile forwarded the user's
   `ANTHROPIC_CUSTOM_HEADERS`.**
   `ProfileStore::settings_for_start` blanks `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` for
   key-helper profiles but leaves `ANTHROPIC_CUSTOM_HEADERS` alone, so the headers from the
   user's, project or local settings (or the process environment) reach the profile's gateway.
   A user who keeps a credential there (for example `x-api-key: …` for their usual gateway)
   sends it to every gateway profile. The probe showed it with a synthetic key; with the user's
   real settings the same header arrived with an empty value, so nothing real leaked. The fix
   belongs in the profile settings (blank the variable, or let the profile own its headers).
   The fix blanks it in the profile settings and strips it from the agent's environment; the
   rerun shows only the profile's key, in both `Authorization` and `x-api-key`.
2. **The CLI checks the gateway before it asks for the key.** `claude` sends
   `HEAD /api/hello` to `ANTHROPIC_BASE_URL` with no credential before it runs `apiKeyHelper`.
   The ruling's "no request reached the listener before the helper was used" cannot hold with
   `claude` 2.1.355. Ruling R22 allows credential-free requests and requires every
   credential-bearing request to carry exactly the profile's key; the tests now check that.
3. **`settingsDelivery` matters for the profile path (fixed in `71067d0`).** The sidecar left it
   unset, so the SDK
   uses `'argv'`: the profile's `--settings` JSON (gateway base URL, model mapping, helper path
   and profile id) is on `claude`'s command line, readable by other users of the machine. The
   probe checked that it is there and that the key itself is on no command line. Every sidecar
   also prints one `CLAUDE_SDK_SETTINGS_ARGV_DEPRECATED` warning to stderr, which the host relays
   as `[agent]` lines. A later SDK release defaults to `'initialize'`, which needs `claude`
   2.1.327 or newer, and Peroun runs whatever `claude` the user has installed: it should set
   `settingsDelivery` explicitly. The fix sets `'initialize'` and refuses a profile start on a
   `claude` older than 2.1.327; the rerun found no profile settings on any command line and no
   deprecation warning.
4. **`ready` comes only with the first prompt.** The SDK emits `system/init` when it handles the
   first user message, so a new session stays "Starting" with no mode, model, MCP servers or
   slash commands until the user sends something. The composer is not gated on `ready`, so
   nothing deadlocks. The SDK's `initializationResult()` and `supportedCommands()` could fill
   these in at start.
5. **Any start settings strip the auth environment.** `start_params` sets `stripAuthEnv` whenever
   settings are passed, so the probe's model-only settings removed `ANTHROPIC_API_KEY` and
   `ANTHROPIC_AUTH_TOKEN` (and, after `71067d0`, `ANTHROPIC_CUSTOM_HEADERS`) from the agent's
   environment. Harmless here (the user authenticates
   through their own `apiKeyHelper`) and today only profiles pass settings, but a per-session
   model choice sent as settings would log out a user whose key lives in the environment.
6. **A gateway that answers 401 keeps the turn running.** The CLI retried 4 times in about 5 s
   and had not ended the turn when the probe closed the session. The chat view shows a long
   "running" against a wrong key.
7. **Interrupt works and reports an error.** `turnEnd` came 40–55 ms after `interrupt()` across
   runs, with `isError` true. `sleep 30` ran without a permission request in `default` mode, so
   a permission card is not a reliable sign that a long command is about to run.
8. **Plan mode** returns to `default` after approval and the agent carries on with the plan in
   the same turn. With `plansDirectory` set to `.claude/plans` in the start settings the plan
   file stays in the project; without it the CLI writes to `~/.claude/plans` (S2).
9. **R4 holds:** the start's `permissionMode` overrides the user's `defaultMode` of `plan`.
10. **Resume keeps the session id**: the resumed session appends to the same transcript.
11. **A blocked prompt's reason** includes the hook's command line in brackets before its
    message, so the chat view shows the project's hook command.
12. **Clean-up:** after every run no sidecar, `claude` or helper process was left, and every
    scratch folder was gone.

## Sessions created by the probe

The probe ran the suite twice and the gateway checks three more times. Its sessions are
ordinary agent sessions in the agent's projects folder, one folder per scratch path, named
`…-T-peroun-e2e-<random>`. Nothing was deleted; remove these when convenient:

```text
065358b6-3d97-451b-82e9-b529792a1a82  082a2d12-7dc5-448c-8d06-f26256e14e5a
10f83586-b7f1-406c-b7c0-6df5e9380da6  12f9ee64-aba4-46c3-8f84-5d05f6dbb9f8
2296c3a2-ed3c-4351-bd4c-226595b956eb  32d1ad12-f81b-4321-a95b-3db36c845b9a
3ffe6771-ff81-497c-ad60-e8d8b33818e1  545b9c03-6ed5-4e69-9a61-fbd3bf395563
59e92ad0-7a50-45a8-91b6-377f9ff9e2d7  6a837727-bc72-411c-9de6-3eab92a1c393
6ccd554e-d4bf-49ce-994a-6cb229601caa  783adefa-2d07-46cd-a5f3-09bccfd3144d
a510c1fa-c448-4b76-8c5e-9433453ccfd6  ac993f08-0f27-44fe-89be-97dfec636fa4
bdec583d-3c12-43de-90ba-451660b868d6  c7956ea8-cc0b-434f-a4af-188f14e8d1cc
c79d8a5e-bd31-41a2-8ef3-c03f98435ff3  e229b0d2-40ee-4bd4-8ebf-178048f28485
f90a0b26-f729-4fee-b1c3-5c32f8ad263c  6ee5b8ea-c095-4eba-89e6-07c64a883d90
6fa7515f-e06b-4474-9fd4-c41ea10d402e  c2f19af5-263e-406d-be4c-a640f5d3aa5e
```

The eight gateway sessions never reached a model (the fake gateway answered 401); the rest hold
only the probe's own prompts and haiku's short replies.
