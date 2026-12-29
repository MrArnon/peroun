// Writes fixtures/release-1-1/limits/*.json from the literals below: P10-S2's records
// (docs/spikes/s14-plan-limits-probe.md) with every time, id and path made synthetic.
// `node fixtures/release-1-1/limits/make-limits.mjs` writes the files again.
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const write = (name, value) =>
  writeFileSync(join(root, name), `${JSON.stringify(value, null, 2)}\n`);

// The synthetic "now" (unix seconds) and the resets the header sets name.
const T = 1800000000;
const H5 = T + 3 * 3600;
const D7 = T + 4 * 86400;
const OI = T + 5 * 86400;
const OV = T + 20 * 86400;
const RJ = T + 1860;
const P = "anthropic-ratelimit-unified-";

const sent = (u5, u7, extra = {}) => ({
  [`${P}status`]: "allowed",
  [`${P}reset`]: String(H5),
  [`${P}representative-claim`]: "five_hour",
  [`${P}5h-utilization`]: String(u5),
  [`${P}5h-reset`]: String(H5),
  [`${P}5h-status`]: "allowed",
  [`${P}7d-utilization`]: String(u7),
  [`${P}7d-reset`]: String(D7),
  [`${P}7d-status`]: "allowed",
  [`${P}overage-status`]: "rejected",
  [`${P}overage-disabled-reason`]: "org_level_disabled",
  ...extra,
});
const oi = {
  [`${P}7d_oi-utilization`]: "0.55",
  [`${P}7d_oi-reset`]: String(OI),
  [`${P}7d_oi-status`]: "allowed",
};

// Each set: the HTTP status the fake service answers and the headers it adds.
const headers = {
  first: { http: 200, headers: sent(0.38, 0.12) },
  unchanged: { http: 200, headers: sent(0.38, 0.12) },
  moved: { http: 200, headers: sent(0.41, 0.12) },
  rounding: { http: 200, headers: sent(0.412, 0.12) },
  weeklyClaim: {
    http: 200,
    headers: sent(0.41, 0.7, {
      [`${P}representative-claim`]: "seven_day",
      [`${P}reset`]: String(D7),
    }),
  },
  overageIncluded: { http: 200, headers: sent(0.41, 0.7, oi) },
  modelClaim: {
    http: 200,
    headers: sent(0.41, 0.7, {
      ...oi,
      [`${P}representative-claim`]: "seven_day_sonnet",
      [`${P}reset`]: String(D7),
    }),
  },
  warning: {
    http: 200,
    headers: sent(0.92, 0.7, {
      [`${P}status`]: "allowed_warning",
      [`${P}5h-status`]: "allowed_warning",
      [`${P}5h-surpassed-threshold`]: "0.9",
    }),
  },
  rejected: {
    http: 429,
    headers: sent(1, 0.7, {
      [`${P}status`]: "rejected",
      [`${P}reset`]: String(RJ),
      [`${P}5h-reset`]: String(RJ),
      [`${P}5h-status`]: "rejected",
      [`${P}5h-surpassed-threshold`]: "1",
    }),
    body: {
      type: "error",
      error: { type: "rate_limit_error", message: "Synthetic limit reached" },
    },
  },
  overageInUse: {
    http: 200,
    headers: (({ [`${P}overage-disabled-reason`]: _, ...h }) => ({
      ...h,
      ...oi,
      [`${P}status`]: "rejected",
      [`${P}5h-utilization`]: "1.0",
      [`${P}5h-status`]: "rejected",
      [`${P}7d-utilization`]: "0.7",
      [`${P}overage-status`]: "allowed",
      [`${P}overage-in-use`]: "true",
      [`${P}overage-reset`]: String(OV),
    }))(sent(1, 0.7)),
  },
};

const w = (utilization, resetsAt, status = "allowed", extra = {}) => ({
  utilization,
  resetsAt,
  status,
  ...extra,
});
const off = { overageStatus: "rejected", overageDisabledReason: "org_level_disabled" };
const info = (top, windows) => ({ ...top, isUsingOverage: false, unifiedWindows: windows });
const allowed5h = { status: "allowed", resetsAt: H5, rateLimitType: "five_hour", ...off };
const event = (rate_limit_info) => ({
  type: "rate_limit_event",
  rate_limit_info,
  uuid: "00000000-0000-4000-8000-0000000000e1",
  session_id: "00000000-0000-4000-8000-000000000001",
});
const wins = (u5, u7, more = {}) => ({
  five_hour: w(u5, H5),
  seven_day: w(u7, D7),
  ...more,
});
const oiWin = { seven_day_overage_included: w(0.55, OI) };

// Sessions through the agent library, one request per turn; `event` is the rate_limit_event that
// followed the reply, null when none came.
const tokenEnv = { CLAUDE_CODE_OAUTH_TOKEN: "FAKE_OAUTH_sample_0000" };
const events = {
  program: "2.1.358 on macOS; 2.1.353, the library's Linux build, sent the same events",
  library: "0.3.353",
  scale: "utilization is a share of 1 (0.38 is 38% used); above 1 can occur",
  sessions: [
    {
      access: "made-up subscription token",
      env: tokenEnv,
      turns: [
        { headers: "first", event: event(info(allowed5h, wins(0.38, 0.12))) },
        { headers: "unchanged", event: null },
        { headers: "moved", event: event(info(allowed5h, wins(0.41, 0.12))) },
        { headers: "rounding", event: null },
        {
          headers: "weeklyClaim",
          event: event(
            info({ ...allowed5h, resetsAt: D7, rateLimitType: "seven_day" }, wins(0.41, 0.7)),
          ),
        },
        { headers: "overageIncluded", event: event(info(allowed5h, wins(0.41, 0.7, oiWin))) },
        {
          headers: "warning",
          event: event({
            status: "allowed_warning",
            resetsAt: H5,
            rateLimitType: "five_hour",
            utilization: 0.92,
            ...off,
            isUsingOverage: false,
            surpassedThreshold: 0.9,
            unifiedWindows: {
              five_hour: w(0.92, H5, "allowed_warning", { surpassedThreshold: 0.9 }),
              seven_day: w(0.7, D7),
            },
          }),
        },
      ],
    },
    {
      access: "made-up subscription token",
      env: tokenEnv,
      turns: [
        { headers: "first", event: event(info(allowed5h, wins(0.38, 0.12))) },
        {
          headers: "modelClaim",
          event: event(
            info(
              { ...allowed5h, resetsAt: D7, rateLimitType: "seven_day_sonnet" },
              wins(0.41, 0.7, oiWin),
            ),
          ),
        },
      ],
    },
    {
      access: "made-up subscription token",
      env: tokenEnv,
      turns: [
        { headers: "first", event: event(info(allowed5h, wins(0.38, 0.12))) },
        {
          headers: "overageInUse",
          event: event({
            status: "rejected",
            resetsAt: H5,
            rateLimitType: "five_hour",
            overageStatus: "allowed",
            overageResetsAt: OV,
            isUsingOverage: true,
            overageInUse: true,
            unifiedWindows: {
              five_hour: w(1, H5, "rejected"),
              seven_day: w(0.7, D7),
              ...oiWin,
            },
          }),
          reply: "answered",
        },
      ],
    },
    {
      access: "made-up subscription token",
      env: tokenEnv,
      turns: [
        { headers: "first", event: event(info(allowed5h, wins(0.38, 0.12))) },
        {
          headers: "rejected",
          event: event(
            info(
              { ...allowed5h, status: "rejected", resetsAt: RJ },
              { five_hour: w(1, RJ, "rejected", { surpassedThreshold: 1 }), seven_day: w(0.7, D7) },
            ),
          ),
          reply: "rejected.json",
        },
      ],
    },
    ...[
      [
        "a made-up key",
        { ANTHROPIC_API_KEY: "FAKE_KEY_sample_0000" },
        ["first", "unchanged", "moved"],
      ],
      ["a key helper", { settings: { apiKeyHelper: "/work/bin/key-helper" } }, ["first"]],
      [
        "a gateway's made-up bearer token",
        { ANTHROPIC_AUTH_TOKEN: "FAKE_GATEWAY_sample_0000" },
        ["first"],
      ],
    ].map(([access, env, sets]) => ({
      access,
      env,
      turns: sets.map((h) => ({ headers: h, event: null })),
    })),
  ],
};

// The frames after a rejected window (the 429 above), the reset time made synthetic. The same with
// autoContinueAtUsageLimit set in the user's settings or the session's: no wait, no api_retry.
const line = "You've hit your 5-hour limit · resets 8:31am (UTC)";
const rejected = {
  frames: [
    { type: "rate_limit_event", note: "the rejected turn's event in events.json" },
    {
      type: "assistant",
      error: "rate_limit",
      is_api_error_message: true,
      api_error_status: 429,
      api_error: "usage_limit_reached",
      api_error_type: "rate_limit_error",
      api_error_params: {
        rate_limit_info: { ...allowed5h, status: "rejected", resetsAt: RJ, isUsingOverage: false },
        limit_kind: "session",
        plan_limit_line: line,
      },
      message: { model: "<synthetic>", role: "assistant", content: [{ type: "text", text: line }] },
    },
    {
      type: "result",
      subtype: "success",
      is_error: true,
      terminal_reason: "api_error",
      api_error_status: 429,
      api_error_type: "rate_limit_error",
      api_error: "usage_limit_reached",
      result: line,
    },
  ],
  thrown: `Claude Code returned an error result: ${line}`,
  timeZone: "the message names the process's time zone (TZ=UTC here)",
};

const retryBase = {
  type: "system",
  subtype: "api_retry",
  attempt: 1,
  max_retries: 10,
  retry_delay_ms: 522,
  uuid: "00000000-0000-4000-8000-0000000000a1",
  session_id: "00000000-0000-4000-8000-000000000001",
};
const retry = {
  waitingOnLimit: {
    source: "the library's type (SDKAPIRetryMessage.usage_limit), not produced by the probe",
    frame: {
      ...retryBase,
      error_status: 429,
      error: "rate_limit",
      usage_limit: { rate_limit_type: "five_hour", resets_at: RJ },
    },
  },
  waitingOnLimitUnnamed: {
    source: "the library's type: rate_limit_type is absent when the service named no limit",
    frame: { ...retryBase, error_status: 429, error: "rate_limit", usage_limit: { resets_at: RJ } },
  },
  connectionRefused: {
    source: "observed: the model service unreachable",
    frame: { ...retryBase, error_status: null, error: "unknown" },
  },
};

// accountInfo() asked before the first prompt; ms is how long it took from the session's start
// (it waits for the program to start); no case made a model request or reached another host.
const acct = (accountInfo, initApiKeySource, ms, extra = {}) => ({
  accountInfo,
  initApiKeySource,
  ms,
  modelRequests: 0,
  refused: 0,
  ...extra,
});
const accountInfo = {
  key: acct(
    { tokenSource: "none", apiKeySource: "ANTHROPIC_API_KEY", apiProvider: "firstParty" },
    "ANTHROPIC_API_KEY",
    54,
  ),
  keyHelper: acct({ tokenSource: "apiKeyHelper", apiProvider: "firstParty" }, "apiKeyHelper", 195),
  subscriptionToken: acct(
    { tokenSource: "CLAUDE_CODE_OAUTH_TOKEN", apiProvider: "firstParty" },
    "none",
    226,
  ),
  gatewayBearer: acct(
    { tokenSource: "ANTHROPIC_AUTH_TOKEN", apiProvider: "firstParty" },
    "none",
    270,
  ),
  storedSignIn: acct({ subscriptionType: "Claude Max", apiProvider: "firstParty" }, "none", 42, {
    where: "the Linux container, a synthetic .credentials.json (subscriptionType max)",
    refused: 1,
    refusedNote:
      "one connection to the account host at the program's start, with or without this call",
  }),
  bedrock: acct({ apiProvider: "bedrock" }, "none", 77, {
    turnRefused: "the model requests went to the provider's two hosts and were refused",
  }),
  vertex: acct({ apiProvider: "vertex" }, "none", 72, {
    turnRefused: "the model requests went to the provider's host and were refused",
  }),
  signedOut: acct({ tokenSource: "none", apiProvider: "firstParty" }, "none", 44, {
    where: "the Linux container, an empty config folder",
  }),
  baseUrl:
    "every case but bedrock and vertex had ANTHROPIC_BASE_URL on the fake service; a key helper with the first party's address answered the same",
};

// `claude auth status --json` in the Linux container (the library's build, 2.1.353).
const dirs = {
  analyticsDisabled: true,
  projectsDirectory: "/work/config/projects",
  configDirectory: "/work/config",
  loginExpiresAt: null,
  consoleProfileSignInOffered: true,
};
const stored = (subscriptionType, planTier) => ({
  exit: 0,
  refused: 1,
  json: {
    loggedIn: true,
    authMethod: "claude.ai",
    apiProvider: "firstParty",
    ...dirs,
    email: null,
    orgId: null,
    orgName: null,
    subscriptionType,
    storedClaudeAiLogin: true,
    planTier,
  },
});
const authStatus = {
  windows: "no field of any answer names a limit window or its use",
  signedOut: {
    exit: 1,
    refused: 0,
    json: { loggedIn: false, authMethod: "none", apiProvider: "firstParty", ...dirs },
  },
  key: {
    exit: 0,
    refused: 0,
    json: {
      loggedIn: true,
      authMethod: "api_key",
      apiProvider: "firstParty",
      ...dirs,
      apiKeySource: "ANTHROPIC_API_KEY",
    },
  },
  subscriptionToken: {
    exit: 0,
    refused: 0,
    json: { loggedIn: true, authMethod: "oauth_token", apiProvider: "firstParty", ...dirs },
  },
  storedSignInMax: stored("max", "max_other"),
  storedSignInPro: stored("pro", "pro"),
};

// The library's experimental usage method (not used in 1.1.0): recorded only.
const none = { subscription_type: null, rate_limits_available: false, rate_limits: null };
const usageMethod = {
  key: { before: none, modelRequests: 0, refused: 0 },
  subscriptionToken: { before: none, after: none, modelRequests: 0, refused: 0 },
  storedSignIn: {
    before: { subscription_type: "max", rate_limits_available: true, rate_limits: null },
    after: {
      subscription_type: "max",
      rate_limits_available: true,
      rate_limits: {
        five_hour: { utilization: 38, resets_at: new Date(H5 * 1000).toISOString() },
        seven_day: { utilization: 12, resets_at: new Date(D7 * 1000).toISOString() },
      },
    },
    modelRequests: 0,
    refused: 1,
    note: "before the first reply it had nothing (its account request refused); after it, the reply's headers on a 0-100 scale",
  },
};

write("headers.json", headers);
write("events.json", events);
write("rejected.json", rejected);
write("retry.json", retry);
write("account-info.json", accountInfo);
write("auth-status.json", authStatus);
write("usage-method.json", usageMethod);
