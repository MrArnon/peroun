import type { AgentEvent, PlanLimit } from "../protocol.js";

type Dict = Record<string, unknown>;

const isDict = (v: unknown): v is Dict => typeof v === "object" && v !== null && !Array.isArray(v);
const word = (v: unknown): string | null => (typeof v === "string" && v ? v : null);
const seconds = (v: unknown): number | null =>
  typeof v === "number" && Number.isFinite(v) ? v : null;

function percent(utilization: unknown): number | null {
  if (typeof utilization !== "number" || !Number.isFinite(utilization)) return null;
  return Math.min(100, Math.max(0, Math.round(utilization * 100)));
}

function status(v: unknown): PlanLimit["status"] {
  switch (v) {
    case "allowed":
      return "allowed";
    case "allowed_warning":
      return "warning";
    case "rejected":
      return "reached";
    default:
      return null;
  }
}

const MODEL_WEEK = "seven_day_";

function windowOf(name: string | null): Pick<PlanLimit, "window" | "label"> {
  if (name === null) return { window: "other", label: null };
  if (name === "five_hour") return { window: "fiveHour", label: null };
  if (name === "seven_day") return { window: "sevenDay", label: null };
  if (name === "seven_day_overage_included") return { window: "overage", label: name };
  if (name.startsWith(MODEL_WEEK) && name.length > MODEL_WEEK.length) {
    return { window: "sevenDayModel", label: name.slice(MODEL_WEEK.length) };
  }
  return { window: "other", label: name };
}

function fromWindow(name: string, entry: Dict, seenAt: number): PlanLimit {
  return {
    ...windowOf(name),
    usedPercent: percent(entry.utilization),
    status: status(entry.status),
    resetsAt: seconds(entry.resetsAt),
    seenAt,
  };
}

function extraUsage(info: Dict, seenAt: number): PlanLimit | null {
  if (info.overageDisabledReason != null) return null;
  const inUse = info.isUsingOverage === true || info.overageInUse === true;
  if (!inUse && info.overageStatus !== "allowed_warning") return null;
  return {
    window: "overage",
    label: null,
    usedPercent: null,
    status: status(info.overageStatus),
    resetsAt: seconds(info.overageResetsAt),
    seenAt,
  };
}

function rateLimits(info: Dict, seenAt: number): PlanLimit[] {
  const limits: PlanLimit[] = [];
  const windows = isDict(info.unifiedWindows) ? info.unifiedWindows : {};
  for (const [name, entry] of Object.entries(windows)) {
    if (isDict(entry)) limits.push(fromWindow(name, entry, seenAt));
  }
  const top = word(info.rateLimitType);
  if (top !== null && !isDict(windows[top])) limits.push(fromWindow(top, info, seenAt));
  const extra = extraUsage(info, seenAt);
  if (extra) limits.push(extra);
  return limits;
}

function retryLimit(usage: Dict, seenAt: number): PlanLimit {
  return {
    ...windowOf(word(usage.rate_limit_type)),
    usedPercent: null,
    status: "reached",
    resetsAt: seconds(usage.resets_at),
    seenAt,
  };
}

export function planLimitEvents(m: Record<string, unknown>): AgentEvent[] {
  const seenAt = Date.now();
  let limits: PlanLimit[] = [];
  if (m.type === "rate_limit_event" && isDict(m.rate_limit_info)) {
    limits = rateLimits(m.rate_limit_info, seenAt);
  } else if (m.type === "system" && m.subtype === "api_retry" && isDict(m.usage_limit)) {
    limits = [retryLimit(m.usage_limit, seenAt)];
  }
  return limits.length > 0 ? [{ kind: "planLimits", limits }] : [];
}

const USAGE_KINDS = new Set(["anthropicApiKey", "gateway", "bedrock", "vertex"]);
const USAGE_TOKENS = new Set(["apiKeyHelper", "ANTHROPIC_AUTH_TOKEN"]);
const PLAN_TOKENS = new Set([
  "CLAUDE_CODE_OAUTH_TOKEN",
  "CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR",
  "claude.ai",
  "CCR_OAUTH_TOKEN_FILE",
]);

export function accessEvent(info: unknown, profileKind: string | null): AgentEvent | null {
  if (!isDict(info)) return null;
  const provider = word(info.apiProvider);
  const keySource = word(info.apiKeySource);
  const tokenSource = word(info.tokenSource) ?? "";
  const plan = word(info.subscriptionType);
  const usage =
    USAGE_KINDS.has(profileKind ?? "") ||
    (provider !== null && provider !== "firstParty") ||
    (keySource !== null && keySource !== "none") ||
    USAGE_TOKENS.has(tokenSource);
  if (usage) return { kind: "planAccess", access: "usage", plan: null };
  if (plan !== null || PLAN_TOKENS.has(tokenSource)) {
    return { kind: "planAccess", access: "plan", plan };
  }
  return { kind: "planAccess", access: "unknown", plan: null };
}
