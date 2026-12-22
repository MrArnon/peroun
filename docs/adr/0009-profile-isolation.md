# 0009: Isolate connection profiles from the user's credentials

- Status: accepted
- Date: 2026-12-22

## Context and problem

A connection profile becomes `--settings` JSON for the user's installed `claude`, delivered with
the Agent SDK's `settingsDelivery: "initialize"`. The agent still loads the user's user, project
and local settings, and inherits Peroun's environment. Flag settings win only for the keys they
set, so a credential or a provider switch kept there can override a profile or be sent to its
endpoint. The end-to-end probe (spike S3) showed this for `ANTHROPIC_CUSTOM_HEADERS`.

## Options considered

- **Run the agent with no user settings.** Loses the user's hooks, permissions and MCP servers.
- **Blank each leak as it is found.** Leaves the next one open.
- **One policy that blanks every credential source and provider switch a profile does not set.**
  Chosen.

## Decision

`ProfileStore::settings_for_start` applies one isolation policy, `isolate` in
`app/src-tauri/src/profiles.rs`, to every profile except Inherit. Each name below that the
profile does not set itself is set to the empty string. `settings_for` stays unchanged. With
`stripAuthEnv`, the sidecar drops every name the settings blank from the agent's environment.

The names were checked against the pinned `claude` 2.1.355 and the SDK 0.3.353
(`sdk.d.ts` settings documentation, and the credential and provider lists in `sdk.mjs`).

| Name | Kind | Reason |
| --- | --- | --- |
| `ANTHROPIC_API_KEY` | env | Outranks `apiKeyHelper` and would go to the profile's endpoint |
| `ANTHROPIC_AUTH_TOKEN` | env | Outranks `apiKeyHelper` and would go to the profile's endpoint |
| `ANTHROPIC_CUSTOM_HEADERS` | env | Adds the user's headers to every provider's requests |
| `CLAUDE_CODE_OAUTH_TOKEN` | env | The user's sign-in token, a fallback credential |
| `AWS_BEARER_TOKEN_BEDROCK` | env | Bedrock API key; kept for Bedrock profiles, its own mechanism |
| `ANTHROPIC_FOUNDRY_API_KEY` | env | Foundry credential; no profile kind uses Foundry |
| `ANTHROPIC_FOUNDRY_AUTH_TOKEN` | env | Foundry credential; no profile kind uses Foundry |
| `ANTHROPIC_AWS_API_KEY` | env | Anthropic-on-AWS credential; no profile kind uses it |
| `CLAUDE_CODE_USE_BEDROCK` | env | Provider switch; set to `1` by Bedrock profiles |
| `CLAUDE_CODE_USE_VERTEX` | env | Provider switch; set to `1` by Vertex profiles |
| `CLAUDE_CODE_USE_FOUNDRY` | env | Provider switch the CLI documents |
| `CLAUDE_CODE_USE_ANTHROPIC_AWS` | env | Provider switch the CLI documents |
| `CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD` | env | Provider switch the CLI documents |
| `CLAUDE_CODE_USE_MANTLE` | env | Provider switch the CLI documents |
| `CLAUDE_CODE_USE_GATEWAY` | env | Provider switch the CLI documents |
| `ANTHROPIC_BASE_URL` | env | Endpoint; blanked when the profile does not set it |
| `customHeadersHelper` | setting | Adds headers to model requests; an empty value turns off the user's |
| `apiKeyHelper` | setting | Blanked for kinds that use no key helper |

Deliberately left inherited:

| Name | Reason |
| --- | --- |
| AWS config and credential files, `AWS_PROFILE` when unset, AWS SDK variables | Bedrock profiles use the user's own AWS setup |
| `awsAuthRefresh`, `awsCredentialExport` | The user's AWS refresh; run only in Bedrock mode |
| Google application default credentials, `gcpAuthRefresh` | Vertex profiles use the user's own Google Cloud setup |
| `ANTHROPIC_BEDROCK_BASE_URL`, `ANTHROPIC_VERTEX_BASE_URL`, `CLAUDE_CODE_SKIP_*_AUTH` | Part of the user's cloud setup; read only when that provider is selected |
| Other providers' endpoints and tenancy variables | Read only when their switch is on, and every switch is blanked |
| `proxyAuthHelper`, `otelHeadersHelper` | Sent to the user's proxy and telemetry endpoint, not the model endpoint |
| `CLAUDE_CODE_*` in Peroun's own environment | The sidecar already drops all of them for every session |

## Consequences

- A profile reaches only the endpoint and credential it names, whatever the user's settings hold.
- A new credential variable or provider switch in a later CLI needs this record and the policy
  updated together.
- Settings that only change the model no longer strip anything, because only blanked names are
  dropped from the environment.
