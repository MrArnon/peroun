# S14: Plan limits probe (P10-S2)

Run on 2026-12-29 on macOS (arm64) and in the Linux gate's container (`peroun-linux`, arm64), on
`lane/p10-s2` (the design at `lane/p10-design`, `3691b7a4`). Scratch: `/tmp/peroun-p10-s2/`,
deleted after. Versions: the installed default agent program 2.1.358, the agent library 0.3.353
and, in the container, the library's own Linux build of the program (2.1.353, from the gate's
`node_modules` volume; nothing downloaded). Fixtures: `fixtures/release-1-1/limits/`, written by
`limits/make-limits.mjs`.

## Isolation

P10-S1's rules, unchanged. Every macOS run: `env -i` with `HOME`, `USERPROFILE`,
`CLAUDE_CONFIG_DIR`, `CLAUDE_SECURESTORAGE_CONFIG_DIR`, the four `XDG_*` folders, `APPDATA`,
`LOCALAPPDATA`, `TMPDIR` and `CLAUDE_CODE_TMPDIR` under `/tmp/peroun-p10-s2/cases/<case>`; the
traffic, update, telemetry, error-report, survey and marketplace switches on; `ANTHROPIC_BASE_URL`
the fake model service on `127.0.0.1`; under `sandbox-exec` denying every outbound connection but
`localhost`, the owner's `~/.claude`, `~/.claude.json`, `~/.config`, `~/.npmrc` and both keychain
folders, the security server's, trust, launch, notification and window services, and `open` and
`security`. Instead of a closed port, the proxy variables named a recorder on `127.0.0.1` that
writes down each target and refuses it (403), so a request meant elsewhere is recorded as refused
and nothing passes. The keys and tokens were made up (`FAKE_KEY_sample_0000`,
`FAKE_OAUTH_sample_0000`, `FAKE_GATEWAY_sample_0000`) and reached only the fake service. Under
Rule 5, `claude auth status` and the stored sign-in ran only in the container, with `--network
none`, a temporary home, an empty `CLAUDE_CONFIG_DIR` (or one holding a synthetic
`.credentials.json`) and `BROWSER=/bin/false`; on macOS no account command ran. The owner's agent
folder: the same 47 top-level names (the same SHA-256 of the list) before the first run and after
the last, and no `projects/` entry from the probe. Every server started was stopped.

The fake model service was the e2e one, wrapped in scratch to add a named header set to each
`/v1/messages` answer (or to answer 429 with it). Header names are the program's own (its string
table holds `anthropic-ratelimit-unified-` with `status`, `reset`, `representative-claim`,
`5h-utilization`, `5h-reset`, `7d-utilization`, `7d-reset`, `7d_oi`, `overage-status`,
`overage-reset`, `overage-in-use`, `overage-disabled-reason`, `usage-scopes`, the
`surpassed-threshold` suffix and others); values were synthetic.

## L1: the limit events in the stream

- **Only under a subscription token.** With the made-up `CLAUDE_CODE_OAUTH_TOKEN`, a
  `rate_limit_event` followed the reply that carried the headers. Under a key, a key helper and a
  gateway's bearer token (`ANTHROPIC_AUTH_TOKEN`) the same headers gave **no event** in any turn.
  A stored sign-in (container, synthetic credentials) gave the same events as the token.
- **Fields as sent:** `{ type, rate_limit_info, uuid, session_id, written_at }`;
  `rate_limit_info` holds `status` (`allowed`, `allowed_warning`, `rejected`), `resetsAt` (unix
  seconds), `rateLimitType` (the service's representative claim: `five_hour`, `seven_day`,
  `seven_day_sonnet`, …), `overageStatus`, `overageDisabledReason`, `overageResetsAt`,
  `isUsingOverage`, `overageInUse`, and, only on a warning, `utilization` and
  `surpassedThreshold`. It also holds **`unifiedWindows`**, missing from the library's public type
  (an internal field of the program, documented in its own text): one entry per window the
  headers name (`five_hour`, `seven_day`, `seven_day_overage_included`), each
  `{ utilization, resetsAt, status, surpassedThreshold? }`.
- **Scale:** `utilization` is a share of 1 (`0.38` for 38% used), in the windows and at the top;
  the program's own text says values above 1 can occur. The experimental usage method reports
  0 to 100 instead (L3).
- **Freshness: on a change only.** The first reply of every process gives one event; the same
  headers again give none; 0.41 → 0.412 gives none (the program compares rounded percentages,
  reset times, statuses and thresholds); a new window or a new representative claim gives one.
  Nothing comes before the first reply.
- **One event for all windows:** every window in `unifiedWindows`, and the top level for the
  service's representative claim, which is not computed by the program as the tightest (sending
  `seven_day` as the claim made the top level weekly while the five-hour window was the one used
  more).
- **Per-model weekly:** only as the top level's `rateLimitType` (`seven_day_sonnet`) when the
  service names it as the claim, with `status` and `resetsAt` but no `utilization`; none of the
  guessed per-model header names (`7d_sonnet`, `7d_opus`, …) or `usage-scopes` shapes added a
  window, and a warning on it read `allowed` (the program did not know the window).
- **Rejected:** a 429 with the headers gave a `rate_limit_event` with `status: "rejected"`, then a
  synthetic assistant message (`error: "rate_limit"`, `api_error: "usage_limit_reached"`,
  `api_error_params.rate_limit_info` and `plan_limit_line`, the text "You've hit your 5-hour limit ·
  resets 8:31am (UTC)", in the process's time zone), then an error result; the library throws.
  With extra usage in use (`overage-in-use`) the reply was answered though the five-hour window
  read `rejected`: `overageStatus: "allowed"`, `isUsingOverage` and `overageInUse` true,
  `overageResetsAt`; no share of extra usage reached the event. With extra usage off, every event
  carried `overageStatus: "rejected"` and an `overageDisabledReason`.
- **`api_retry` on a limit: not produced.** With `autoContinueAtUsageLimit: true` in the user's
  settings file or the session's flag settings, under the token and under the stored sign-in, a
  window resetting 30 s later still ended the turn as above; no wait, no `api_retry`. Its shape
  (`usage_limit: { rate_limit_type?, resets_at }`, the type absent when the service named none)
  comes from the library's type only (`retry.json`). Other retries (a refused connection) carry
  no `usage_limit`.

## L2: the kind of access

`accountInfo()` asked before the first prompt, then one turn (`account-info.json`). It never made
a request: the fake service logged none during it and the recorder saw none. It answered 42 to
270 ms after the session started (it waits for the program to start; asked later it answers at
once).

| Access | `accountInfo()` | `init`'s `apiKeySource` | Events |
| --- | --- | --- | --- |
| a key | `tokenSource: "none"`, `apiKeySource: "ANTHROPIC_API_KEY"`, `apiProvider: "firstParty"` | `ANTHROPIC_API_KEY` | none |
| a key helper | `tokenSource: "apiKeyHelper"`, `apiProvider: "firstParty"`; no `apiKeySource` | `apiKeyHelper` | none |
| a gateway's bearer token | `tokenSource: "ANTHROPIC_AUTH_TOKEN"`, `apiProvider: "firstParty"` | `none` | none |
| a subscription token | `tokenSource: "CLAUDE_CODE_OAUTH_TOKEN"`, `apiProvider: "firstParty"`; no `subscriptionType` | `none` | yes |
| a stored sign-in (container) | `subscriptionType`, a display name of the product and the plan (not `max`), `apiProvider: "firstParty"`; no `tokenSource` | `none` | yes |
| `CLAUDE_CODE_USE_BEDROCK` | `apiProvider: "bedrock"` only | `none` | — |
| `CLAUDE_CODE_USE_VERTEX` | `apiProvider: "vertex"` only | `none` | — |
| signed out (container) | `tokenSource: "none"`, `apiProvider: "firstParty"` | `none` | — |

A gateway address changes nothing in the answer: every case ran with `ANTHROPIC_BASE_URL` on the
fake service and still read `firstParty`, and a key helper with the first party's address answered
the same. Under the cloud switches (made-up regions and project) the turn's requests went to the
providers' hosts and were refused by the recorder; `accountInfo()` itself made none. The program's
string table lists the token sources `claude.ai`, `CLAUDE_CODE_OAUTH_TOKEN`,
`CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR` and `CCR_OAUTH_TOKEN_FILE` together.

## L3: anything else free and local

- **`claude auth status --json`** (container, `auth-status.json`), 34 to 64 ms: signed out
  `loggedIn: false`, `authMethod: "none"`, exit 1; with a key `authMethod: "api_key"` and
  `apiKeySource`; with the made-up token `authMethod: "oauth_token"` and no `subscriptionType`;
  with a stored sign-in `authMethod: "claude.ai"`, `subscriptionType` (`max`, `pro`),
  `planTier`, `storedClaudeAiLogin: true`. No field names a window or its use. With a stored
  sign-in the program connects once to the account host at start (refused here), whatever the
  command; with the token, the key or nothing it connects nowhere.
- **No command gives the windows:** the program's commands (`--help`) hold none for usage or
  limits; only a reply's headers carry them.
- **The experimental usage method** (`usage-method.json`, recorded only, A72): under a key and the
  token it answered at once with `rate_limits_available: false` and made no request. Under the
  stored sign-in it answered `rate_limits: null` before the first reply (its account request is
  the one refused above) and, after a reply, the reply's header values on a 0 to 100 scale with
  ISO times; it made no model request.

## Rulings

Each names the documents it changes; the spec carries them as Q1 to Q7 under "Amendments from
P10-S2".

1. **L1: events come for a subscription only; the end-to-end test runs under a made-up
   subscription token.** The fake model service gains a header set read from a file. Changes
   A72, A78, P10-T27.
2. **L1: the windows come from `unifiedWindows`, the top level adds the claimed window; a share of
   1.** Per-model weekly carries no share; the overage-included weekly is `overage` with its word;
   extra usage is listed only while in use. Changes A72, A74, P10-T27, P10-T28.
3. **L1: an event means a change; a passed reset reads "Not reported yet".** Changes A74,
   P10-T28.
4. **L1: `rejected` is the limit-reached signal; the retry wait is routed by `usage_limit`.**
   Changes A72, A75, P10-T26, P10-T27.
5. **L2: the kind of access by `apiProvider`, `apiKeySource`, `tokenSource` and
   `subscriptionType`; a limit event always shows.** Changes A73, P10-T27.
6. **L2: the plan's name is kept, never shown.** Changes A77, P10-T28.
7. **L3: nothing free gives the windows before the first reply; A72 holds.** Changes nothing.
