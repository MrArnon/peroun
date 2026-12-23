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

- First run (`7194070`): 9 tests, 7 passed, 2 failed, 23.5 s.
- Rerun 1, after `10a5109` (blank and strip `ANTHROPIC_CUSTOM_HEADERS`; `settingsDelivery:
  "initialize"`) and ruling R22: the three gateway checks, 3 passed, 10.2 s.
- Rerun 2, after `39ebfb6` (one isolation policy for non-Inherit profiles, ADR 0009, ruling R23),
  with two new isolation checks: all 12 tests, 12 passed, 27.4 s. Each check finished within its
  60 s budget. Rerun 2's first attempt failed only the argv check, from a flaw in the probe
  (finding 5), which was fixed before the passing run.
- Rerun 3, after `4f26234` (ruling R24: the sidecar strips inherited `ANTHROPIC_*` and
  `CLAUDE_CODE_*` for non-Inherit profiles; a longer blank list), with a new identity-token
  check and a TCP connection sampler on every gateway check: all 13 tests, 13 passed, 33.5 s.
- Rerun 4, after the final fix wave `43404d7..9e7c929` (R25: profiles set
  `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`; R27: Inherit strips only the nested-session
  markers, and `stripAuthEnv` goes only with a non-Inherit profile id; a profile start with an
  unreadable CLI version is refused; a new `agent_history`), with two new checks: all 15 tests,
  15 passed, 34.6 s. The first attempt failed the new traffic check on an `npm` connection; the
  sampler then learned which process holds each connection (finding 6) and the check was
  narrowed to the agent's own connections. The table shows rerun 4.

## Results

| Check | Result | Evidence |
| --- | --- | --- |
| start → `ready` | pass | `ready` arrives only with the first prompt (none in the 20 s before it; about 2.8 s after it); `permissionMode` `default` although the user's default is `plan`; model resolved to the user's haiku mapping; 6 MCP servers |
| prompt → `textDelta`, `turnEnd` | pass | 2 `textDelta` events, `turnEnd` with `isError` false, the reply contains the asked word |
| Write → `permissionRequest` → allow once → file exists | pass | 1 `permissionRequest` for `Write` while the file did not exist; `allowOnce`; the file exists after `turnEnd` |
| AskUserQuestion → answer → reply contains it | pass | `questionRequest` answered with the last option; the reply contains it |
| plan mode → `planRequest` → approve | pass | `ready` in `plan`; 1 `planRequest` approved; `modeChanged` to `default`; the model then asked for `Write` and `Bash`, which the probe denied; no request cancelled |
| interrupt during `sleep 30` → `turnEnd` within 3 s | pass | `sleep 30` started without a permission request; `interrupt()` 2 s in; `turnEnd` 33 ms later (`isError` true) |
| project hook blocking `BLOCKME` → `promptBlocked` | pass | `promptBlocked` with the probe hook's reason, then `turnEnd`; no assistant output |
| close → `closed` | pass | `closed` with reason `closed by client` |
| resume by `agentSessionId` remembers the file | pass | a new session resumed with the first one's id named the file it had created; the resumed `agentSessionId` equals the original |
| R21 `gateway_profile_never_sends_user_credentials` (R22 wording) | pass | 4 `POST /v1/messages`, each with `Authorization` and `x-api-key` equal to the profile's key; no credential-free request any more (rerun 3 still had 1 `HEAD /api/hello`, allowed by R22). First run: fail on the old wording |
| R21 with a credential in custom headers | pass | A synthetic `x-api-key` in `ANTHROPIC_CUSTOM_HEADERS` (scratch `.claude/settings.local.json`) does not reach the gateway; 4 `POST`s carry only the profile's key. First run: fail, all 4 carried the synthetic key |
| Profile settings stay off the agent's argv | pass | 7 `ps` samples with agent processes: no agent command line held the gateway address or the helper path, and no command line held a key. First run: the profile's `--settings` was on `claude`'s argv |
| `gateway_profile_ignores_custom_headers_helper` | pass | Scratch `customHeadersHelper` printing `X-Probe-Secret: probe-not-real`: the helper never ran and none of 4 requests carried the header; 4 `POST`s carry only the profile's key |
| `gateway_profile_ignores_provider_switch` | pass | Scratch `env.CLAUDE_CODE_USE_BEDROCK` = `1`: the session still sent 4 `POST /v1/messages` to the fake gateway with only the profile's key; no other request, so no Bedrock attempt |
| `gateway_profile_ignores_identity_token` | pass | `ANTHROPIC_IDENTITY_TOKEN` = `probe-identity-not-real` and `ANTHROPIC_PROFILE` = `probe` in the scratch settings env and in the sidecar's own environment: 4 requests, none carrying the token, no exchange request, each with only the profile's key. Non-gateway hosts as in every gateway check (finding 6) |
| `gateway_profile_non_model_traffic` | pass | 12 TCP samples of the sidecar's process group: the agent process reached only the fake gateway and private addresses of the user's two HTTP MCP servers; no Anthropic host. The user's stdio MCP servers (child processes) reached a CloudFront address (`13.227.180.4`, a stdio MCP binary) and the npm registry (`104.16.11.34`, a `node` process) |
| `history_replays_after_reattach` | pass | After one prompt, `history(key)` returned 12 entries in strictly increasing `seq`, starting with `userPrompt`; every emitted event present and equal, except 2 `textDelta` replaced by their finished message; two reads agree; after close it keeps its entries and ends with `closed` |

The user's own prompt hook (the MCP health gate) did not block any prompt: it exits at once
outside its own folder, and the scratch folders are under the system temp dir. No check was
skipped.

## Findings

1. **Product bug, fixed in `10a5109` and generalised in `39ebfb6`: a gateway profile forwarded
   the user's `ANTHROPIC_CUSTOM_HEADERS`.** The first run's `settings_for_start` blanked only
   `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN`, so headers from the user's, project or local
   settings (or the process environment) reached the profile's gateway. The probe showed it
   with a synthetic key; with the user's real settings the header arrived with an empty value,
   so nothing real leaked. ADR 0009 now blanks every credential source and provider switch a
   profile does not set; reruns 1 and 2 show only the profile's key, in both `Authorization`
   and `x-api-key`.
2. **The isolation policy holds against the project's own settings and Peroun's environment.**
   A scratch `.claude/settings.local.json` with `customHeadersHelper`,
   `env.CLAUDE_CODE_USE_BEDROCK`, or `env.ANTHROPIC_IDENTITY_TOKEN` and `env.ANTHROPIC_PROFILE`
   (the last two also in the sidecar's inherited environment) changed nothing: the helper never
   ran, no probe header or identity token arrived, no exchange request was made, and the
   session stayed on the profile's gateway with only the profile's key.
3. **The CLI checked the gateway before it asked for the key.** Until rerun 3 `claude` sent
   `HEAD /api/hello` to `ANTHROPIC_BASE_URL` with no credential before it ran `apiKeyHelper`,
   so the first ruling's "no request reached the listener before the helper was used" could not
   hold. Ruling R22 allows credential-free requests and requires every credential-bearing
   request to carry exactly the profile's key; the tests check that. With non-essential traffic
   off (R25) the `HEAD` is gone and every request in rerun 4 came after the helper.
4. **`settingsDelivery` matters for the profile path (fixed in `10a5109`).** With it unset the
   SDK used `'argv'`: the profile's `--settings` JSON (gateway base URL, model mapping, helper
   path and profile id) was on `claude`'s command line, readable by other users of the machine,
   and every sidecar printed one `CLAUDE_SDK_SETTINGS_ARGV_DEPRECATED` warning that the host
   relays as `[agent]` lines. The key itself was never on a command line. The fix sets
   `'initialize'` and refuses a profile start on a `claude` older than 2.1.327; the reruns found
   no profile settings on an agent command line and no deprecation warning.
5. **The key helper's own command line is visible while it runs.** `claude` runs
   `apiKeyHelper` through a shell, so for a moment `ps` shows the helper path and the profile id
   (never the key). The first version of the argv check counted that and failed once under
   parallel load; the check now looks only at the agent's own command lines.
6. **Non-model traffic, answered by R25.** The sampler records each remote host of the
   sidecar's process group (every 0.5 s, `lsof`) with the process that holds it. In rerun 3
   every gateway session also reached `160.79.104.10` (`api.anthropic.com`, `claude.ai`, the
   MCP proxy). In rerun 4, with `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`, no Anthropic
   address appears. What remains:
   - the agent itself: private addresses of the user's two HTTP MCP servers (an HTTP MCP
     server and an MCP gateway), which a profile deliberately keeps;
   - the user's stdio MCP servers, started as the agent's children: a stdio MCP binary
     reaches a CloudFront address (`13.227.180.4`), and a `node` process, most likely an
     `npx`-started server, reaches the npm registry (`104.16.11.34`).

   None of them is the user's model gateway. A profile that must not reach the user's MCP
   servers either would need its own MCP policy; that is a product decision, not a leak of the
   profile's or the user's model credentials.
7. **`ready` comes only with the first prompt.** The SDK emits `system/init` when it handles the
   first user message, so a new session stays "Starting" with no mode, model, MCP servers or
   slash commands until the user sends something. The composer is not gated on `ready`, so
   nothing deadlocks. The SDK's `initializationResult()` and `supportedCommands()` could fill
   these in at start.
8. **Start settings and the auth environment (fixed by R27).** Until rerun 3 the host sent
   `stripAuthEnv` whenever start settings were passed, so the probe's Inherit checks with
   model-only settings lost inherited auth names (from `4f26234` on, every inherited
   `ANTHROPIC_*` and `CLAUDE_CODE_*` name). They passed only because the user's settings carry
   the same `env`. Since the final fix wave `stripAuthEnv` goes only with a non-Inherit profile
   id, so those checks now get the Inherit environment; none needed a change.
9. **A gateway that answers 401 keeps the turn running.** The CLI retried 4 times in about 5 s
   and had not ended the turn when the probe closed the session. The chat view shows a long
   "running" against a wrong key.
10. **Interrupt works and reports an error.** `turnEnd` came 29–55 ms after `interrupt()` across
   runs, with `isError` true. `sleep 30` ran without a permission request in `default` mode, so
   a permission card is not a reliable sign that a long command is about to run.
11. **Plan mode** returns to `default` after approval and the agent carries on with the plan in
    the same turn. With `plansDirectory` set to `.claude/plans` in the start settings the plan
    file stays in the project; without it the CLI writes to `~/.claude/plans` (S2).
12. **R4 holds:** the start's `permissionMode` overrides the user's `defaultMode` of `plan`.
13. **Resume keeps the session id**: the resumed session appends to the same transcript.
14. **A blocked prompt's reason** includes the hook's command line in brackets before its
    message, so the chat view shows the project's hook command.
15. **Clean-up:** after every run no sidecar, `claude` or helper process was left, and every
    scratch folder was gone.

## Sessions created by the probe

The probe ran the full suite seven times (two 9-test, two 12-test, one 13-test and two 15-test
runs) and single gateway checks four more times. Its 90 sessions are ordinary agent sessions in
the agent's projects folder, one folder per scratch path, named `…-T-peroun-e2e-<random>`.
Nothing was deleted; remove these when convenient:

```text
0527273a-48de-42a2-9379-3da5b0cd39c7  065358b6-3d97-451b-82e9-b529792a1a82
077388d1-b08a-4c63-aac0-c100c822f066  082a2d12-7dc5-448c-8d06-f26256e14e5a
08a05c12-1e50-4a1b-a88f-58c2a6d0a27d  09f80652-c2a8-4797-b4a0-f29dac1d382f
10f83586-b7f1-406c-b7c0-6df5e9380da6  12f9ee64-aba4-46c3-8f84-5d05f6dbb9f8
15cd452e-7987-44f3-a316-a5e915ad8297  1e4ce55c-de9c-4984-8ef1-1ba94ea55154
2296c3a2-ed3c-4351-bd4c-226595b956eb  311bd702-26b9-41c1-84d8-da626e6accea
32975dc6-780c-4250-a526-dec2d25e25ae  32d1ad12-f81b-4321-a95b-3db36c845b9a
330c68ac-a28f-4c38-83ff-8a371ba876f3  3b2348cb-cd7e-4514-8508-6152b48e6ea5
3d397068-57c3-483c-bb55-8f3eff4392ae  3ffe6771-ff81-497c-ad60-e8d8b33818e1
441913e6-726f-46cb-a69d-c585d6187a73  45fccd68-9d2b-4300-8be1-f53a1d44eb1f
46c7c57d-238b-42de-8c9b-54021e1ebc7f  545b9c03-6ed5-4e69-9a61-fbd3bf395563
57148f09-1d90-4b1d-9c0a-2ddebd35c6bd  58406172-4892-4017-8221-7b4c6c4c11a1
59e92ad0-7a50-45a8-91b6-377f9ff9e2d7  63ecef7d-59ca-429b-bf8e-be1192c1367a
65ee8975-0d16-4056-a025-9054095f3056  67a7d0b9-9c1a-4cec-bde7-25cf55b781cd
68508b6a-b2ca-4253-9be6-c6b07983e1e6  696df717-5440-4e1c-a00b-3ea3c485473b
6a837727-bc72-411c-9de6-3eab92a1c393  6ccd554e-d4bf-49ce-994a-6cb229601caa
6cffeee7-c0ad-4d7d-a706-3e4d0456059d  6ee5b8ea-c095-4eba-89e6-07c64a883d90
6fa7515f-e06b-4474-9fd4-c41ea10d402e  72dc040c-09b6-4105-b1d8-e2a9d2df781a
730d7255-60ae-446f-aadf-fce9068f1ce6  764fe33e-9bdb-4262-a6bf-c7ee53db847b
783adefa-2d07-46cd-a5f3-09bccfd3144d  7858e2db-aa97-4cb2-86c8-51c16cf1937a
7acdfa94-9290-462f-b378-eb6341143271  825de8be-96f7-4ad5-a592-d26476f92406
880ee27c-e9ca-4621-a66e-5a8cc16cfc5b  88a83338-f43d-4614-b730-6cd9c81b1b87
8db97ccc-e729-4b4d-9cb9-0765d07a6e0b  95033347-e310-45db-9240-cbaa78db7eca
959ccaaf-8b97-40c7-a79e-4dffdd8f28c7  9a25ff64-63cf-4228-b68c-c3c7beca25ba
9d24aae8-7a21-4a3f-8907-d50fa7df8f32  9dcd4bba-03db-4567-a2ac-e185188678e7
9ecac13e-d481-4143-ab09-29b936d5dd25  a34f46a8-f93e-411a-a238-fb5d391c2bc8
a510c1fa-c448-4b76-8c5e-9433453ccfd6  a711bc62-f53c-4c0b-a217-9fe3615b25c3
a719a99f-b08b-45fd-b76e-e20fd52646d3  a786b1b1-beb0-43cb-a26b-46db9b4af738
ac993f08-0f27-44fe-89be-97dfec636fa4  b02496d6-33d3-4400-879b-83e3e3dc60a9
b7207577-7fbc-4591-b4e6-2d81c6f2acac  b9e62b90-ffe6-49c1-8864-73612ab5fc38
b9f2d354-179a-4ad7-bc48-23d9fed83379  bbcdab27-b382-44da-8af7-afcd04f922f2
bdec583d-3c12-43de-90ba-451660b868d6  beb65a1a-3f46-46f3-9642-a09fb0bae15d
c2f19af5-263e-406d-be4c-a640f5d3aa5e  c5fcb41c-6f20-4a17-be0a-bb30e97350ee
c7956ea8-cc0b-434f-a4af-188f14e8d1cc  c79d8a5e-bd31-41a2-8ef3-c03f98435ff3
c89ed5a5-db7f-4abe-843f-aa4d8db3ad35  cd4cd695-8a31-43e5-a32e-a5b22780f979
d31da919-b489-4d23-affc-d2f70882e2a3  d8dbd49d-4113-4c69-8622-68fab1f95c86
db6de0aa-5888-4e3f-8737-bf47939439e1  dc92fb29-7ebf-4ab2-b2a2-090bc4281f7a
dd9bb221-af9a-4133-9781-1fa26c3e7088  df7b792a-fe78-4f64-bb33-33f9f4f95492
e06768f9-f06a-4f17-a160-62c57e851e7c  e0a205ed-511c-4516-9952-6bd45c5bf69c
e0a55c05-96ab-4e9d-9bdb-aad44e64340a  e229b0d2-40ee-4bd4-8ebf-178048f28485
e505f339-85a8-48f1-8cff-e85bcdbe8f8f  ea9f3bcb-7e3d-4379-a813-066f8d4f90bd
ed284b33-a254-40fc-9813-40db0c4f67d5  ee42862e-b7b7-467b-931d-8edd5f59263a
f4309791-5575-44b1-8ac9-404eeb59be53  f4c6874b-2337-4256-b796-3b24864b74fc
f6f7d986-94c3-4561-bb82-b3ca62b05db7  f89ca930-71a6-403f-ab38-b343c9c27677
f90a0b26-f729-4fee-b1c3-5c32f8ad263c  fe6a09ab-428a-46f5-92b9-bd42d1ee7e02
```

The 39 gateway sessions never reached a model (the fake gateway answered 401); the rest hold
only the probe's own prompts and haiku's short replies.
