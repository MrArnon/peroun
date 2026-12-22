# 0009: Isolate connection profiles from the user's credentials

- Status: accepted
- Date: 2026-12-22

## Context and problem

A connection profile becomes `--settings` JSON for the user's installed `claude`, delivered with
the Agent SDK's `settingsDelivery: "initialize"`. The agent still loads the user's user, project
and local settings, and inherits Peroun's environment. Flag settings win only for the keys they
set, so a credential, endpoint or provider switch kept there can override a profile or be sent to
its endpoint. The end-to-end probe (spike S3) showed this for `ANTHROPIC_CUSTOM_HEADERS`.

## Options considered

- **Run the agent with no user settings.** Loses the user's hooks, permissions and MCP servers.
- **Blank each leak as it is found.** Leaves the next one open.
- **Strip the inherited agent environment by prefix, and blank a derived list of names in the
  settings.** Chosen.

## Decision

Two layers apply to every profile except Inherit. Inherit passes no settings and changes nothing.

1. **Environment.** The sidecar starts the agent without any inherited variable whose name starts
   with `ANTHROPIC_` or `CLAUDE_CODE_`, compared case-insensitively, and without any name the
   settings blank. The profile's own values arrive through the settings. The keep list is below.
2. **Settings.** `ProfileStore::settings_for_start` applies `isolate` in
   `app/src-tauri/src/profiles.rs`. Each listed name that the profile does not set, and that is
   not the kind's own mechanism, is set to the empty string in the settings `env`. Those values
   win over the user's settings files. `settings_for` is unchanged.

Kept in the environment:

| Name | Reason |
| --- | --- |
| `CLAUDE_CONFIG_DIR` | Locates the user's own Claude configuration, which the session loads; it holds no credential |

No `CLAUDE_CODE_*` toggle is kept. The sidecar already drops all of them for every session.

### How the list was built

The pinned `claude` 2.1.355 is a native build. Its JavaScript is compiled in, so the CLI's code
cannot be read. The list comes from read-only sources:

- **SDK lists.** `@anthropic-ai/claude-agent-sdk` 0.3.353 ships the same environment tables in
  readable form (`sdk.mjs`): the credential list `Ub`, the provider list `Am` and the endpoint
  table `ant`, the redaction lists `$tt` and `ztt`, the file-descriptor list `unt`, the mTLS
  set `e4t`, and the host list `hnt`. Its authentication pass-through list is the one that ends
  with `ANTHROPIC_PROFILE` and `ANTHROPIC_CONFIG_DIR`.
- **CLI block.** A byte search of the `claude` binary for `ANTHROPIC_` and `CLAUDE_CODE_` names.
  It finds a sorted authentication-variable block that begins with `AGENT_PROXY_AUTH_TOKEN`.
- **Selection.** A name was kept when it carries or locates a credential, token, key or
  certificate, selects the model provider, or routes model traffic: a socket or a provider base
  URL.

Re-derive the list on every CLI or SDK upgrade.

| Name | Reason | Source |
| --- | --- | --- |
| `ANTHROPIC_API_KEY` | API key; outranks `apiKeyHelper` | SDK `Ub`, CLI block |
| `ANTHROPIC_AUTH_TOKEN` | Bearer token; outranks `apiKeyHelper` | SDK `Ub`, CLI block |
| `ANTHROPIC_CUSTOM_HEADERS` | Extra headers on every provider's requests | SDK `ant`, `$tt` |
| `ANTHROPIC_FOUNDRY_API_KEY` | Foundry credential | SDK `Ub`, CLI block |
| `ANTHROPIC_FOUNDRY_AUTH_TOKEN` | Foundry credential | SDK `Ub`, CLI block |
| `ANTHROPIC_AWS_API_KEY` | Anthropic-on-AWS credential | SDK `Ub`, CLI block |
| `AWS_BEARER_TOKEN_BEDROCK` | Bedrock API key; kept for Bedrock, its own mechanism | SDK `Ub`, CLI block |
| `ANTHROPIC_IDENTITY_TOKEN` | Workload identity token exchanged for a credential | SDK `ztt` |
| `ANTHROPIC_IDENTITY_TOKEN_FILE` | File holding that identity token | SDK `ztt`, CLI block |
| `ANTHROPIC_FEDERATION_RULE_ID` | Selects the identity federation rule | SDK pass-through, CLI block |
| `ANTHROPIC_ORGANIZATION_ID` | Federation tenancy | SDK pass-through, CLI block |
| `ANTHROPIC_WORKSPACE_ID` | Federation tenancy | SDK pass-through, CLI block |
| `ANTHROPIC_SERVICE_ACCOUNT_ID` | Federation identity | SDK pass-through |
| `ANTHROPIC_SCOPE` | Federation token scope | SDK pass-through |
| `ANTHROPIC_PROFILE` | Selects an Anthropic config profile, which can carry a key | SDK pass-through, CLI block |
| `CLAUDE_CODE_OAUTH_TOKEN` | Sign-in token | SDK `Ub`, CLI block |
| `CLAUDE_CODE_OAUTH_REFRESH_TOKEN` | Sign-in refresh token | SDK `ztt`, CLI block |
| `CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR` | Sign-in token through a file descriptor | SDK `unt`, CLI block |
| `CLAUDE_CODE_SESSIONS_OAUTH_TOKEN` | Sessions sign-in token | SDK `ztt`, CLI block |
| `CLAUDE_CODE_SESSION_ACCESS_TOKEN` | Session access token | SDK pass-through, CLI block |
| `CLAUDE_CODE_SESSION_IDENTITY_TOKEN` | Session identity token | CLI block |
| `CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR` | API key through a file descriptor | SDK `unt`, CLI block |
| `CLAUDE_CODE_GATEWAY_TOKEN_FILE_DESCRIPTOR` | Gateway token through a file descriptor | SDK `unt`, CLI block |
| `CLAUDE_CODE_WEBSOCKET_AUTH_FILE_DESCRIPTOR` | Websocket credential through a file descriptor | SDK `unt`, CLI block |
| `CLAUDE_CODE_HFI_BEARER_TOKEN` | Bearer token | CLI block |
| `CLAUDE_CODE_HOST_CREDS_FILE` | Host-supplied credentials file | SDK pass-through, CLI block |
| `CLAUDE_CODE_HOST_GATEWAY_KEY_HELPER` | Host-supplied key helper | CLI block |
| `CLAUDE_CODE_HOST_AUTH_ENV_VAR` | Names another variable to read a credential from | SDK `hnt`, CLI block |
| `CLAUDE_CODE_CLIENT_CERT` | mTLS client certificate | SDK `e4t` |
| `CLAUDE_CODE_CLIENT_KEY` | mTLS client key | SDK `e4t` |
| `CLAUDE_CODE_CLIENT_KEY_PASSPHRASE` | mTLS key passphrase | SDK `e4t` |
| `CLAUDE_CODE_MARL_SORREL` | Listed with the credentials; meaning not documented | SDK `$tt`, `ztt` |
| `CLAUDE_CODE_USE_BEDROCK` | Provider switch; set to `1` by Bedrock profiles | SDK `Am` |
| `CLAUDE_CODE_USE_VERTEX` | Provider switch; set to `1` by Vertex profiles | SDK `Am` |
| `CLAUDE_CODE_USE_FOUNDRY` | Provider switch | SDK `Am` |
| `CLAUDE_CODE_USE_ANTHROPIC_AWS` | Provider switch | SDK `Am` |
| `CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD` | Provider switch | SDK `Am` |
| `CLAUDE_CODE_USE_MANTLE` | Provider switch | SDK `Am` |
| `CLAUDE_CODE_USE_GATEWAY` | Provider switch | SDK `Am` |
| `CLAUDE_CODE_USE_GATEWAY_AUTH` | Possible provider switch | CLI binary only |
| `CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST` | Hands provider choice to a host | SDK `hnt` |
| `ANTHROPIC_UNIX_SOCKET` | Sends API traffic through a socket instead of the base URL | SDK `hnt` |
| `CLAUDE_CODE_RUNNER_MODEL_SOCKET` | Sends model traffic through a socket | SDK `ztt`, CLI block |
| `ANTHROPIC_BEDROCK_BASE_URL` | Bedrock endpoint; kept for Bedrock, part of its setup | SDK `ant` |
| `ANTHROPIC_VERTEX_BASE_URL` | Vertex endpoint; kept for Vertex, part of its setup | SDK `ant` |
| `ANTHROPIC_FOUNDRY_BASE_URL` | Foundry endpoint | SDK `ant` |
| `ANTHROPIC_AWS_BASE_URL` | Anthropic-on-AWS endpoint | SDK `ant` |
| `ANTHROPIC_GOOGLE_CLOUD_BASE_URL` | Anthropic-on-Google-Cloud endpoint | SDK `ant` |
| `ANTHROPIC_BEDROCK_MANTLE_BASE_URL` | Mantle endpoint | SDK `ant` |
| `customHeadersHelper` (setting) | Adds headers; an empty value turns off the user's | `sdk.d.ts` |

That is 49 environment names and one setting. A kind keeps its own entries: Bedrock keeps
`CLAUDE_CODE_USE_BEDROCK`, `AWS_BEARER_TOKEN_BEDROCK` and `ANTHROPIC_BEDROCK_BASE_URL`, and Vertex
keeps `CLAUDE_CODE_USE_VERTEX` and `ANTHROPIC_VERTEX_BASE_URL`.

The key-helper kinds set `ANTHROPIC_BASE_URL` and `apiKeyHelper` themselves. The cloud kinds leave
both unset. The CLI does not document what an empty value does for them, and in Bedrock or Vertex
mode it does not read them. The environment layer still drops an inherited `ANTHROPIC_BASE_URL`.

Deliberately not blanked:

| Name | Reason |
| --- | --- |
| AWS config and credential files, `AWS_*` variables | Bedrock profiles use the user's own AWS setup |
| Google application default credentials, `GOOGLE_*`, `CLOUDSDK_*` | Vertex profiles use the user's own Google Cloud setup |
| `awsAuthRefresh`, `awsCredentialExport`, `gcpAuthRefresh` | The user's cloud refresh helpers; they run only in that provider's mode |
| `CLAUDE_CODE_SKIP_*_AUTH`, provider tenancy (`ANTHROPIC_FOUNDRY_RESOURCE`, `ANTHROPIC_GOOGLE_CLOUD_*`, `ANTHROPIC_AWS_WORKSPACE_ID`) | Carry no credential, and are read only when their switch is on |
| `CLAUDE_CODE_API_BASE_URL`, `CLAUDE_CODE_CUSTOM_OAUTH_URL` | Account and sign-in endpoints, read on paths an empty value could break; the sign-in tokens are blanked |
| `ANTHROPIC_CONFIG_DIR` | The SDK handles an empty value specially, so it is dropped from the environment instead |
| `proxyAuthHelper`, `otelHeadersHelper`, `HTTPS_PROXY` | They go to the user's proxy and telemetry endpoint, not the model endpoint |
| Other services' tokens (`CLAUDE_CODE_ARTIFACTS_API_TOKEN`, `CLAUDE_CODE_MEMORY_API_TOKEN` and similar) | Sent to their own services, not to the model endpoint |

## Consequences

The guarantee is precise:

- Nothing in Peroun's own environment with an `ANTHROPIC_` or `CLAUDE_CODE_` name reaches a
  profile's agent, except `CLAUDE_CONFIG_DIR`.
- The user's user, project and local settings `env` cannot set any name in the table that the
  profile does not own.
- The user's `customHeadersHelper` is turned off.

Residual risks:

- A value in the user's settings files under a name not on the list still applies. That covers
  a variable a later CLI adds, the names left unblanked above, and the default profile in
  the user's Anthropic config directory.
- Managed settings (MDM, `managed-settings.json`, a policy helper or server-managed settings)
  outrank flag settings. An administrator's `env`, `apiKeyHelper` or `customHeadersHelper` still
  applies to a profile, as the administrator intends.
- The list is only as complete as the SDK's tables and the CLI's string table. Some entries were
  found only in the binary, with no readable code around them.
