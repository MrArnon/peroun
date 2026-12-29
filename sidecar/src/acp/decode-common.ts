import type { AuthMethod } from "../protocol.js";
import { clean, cut, MAX_AUTH_ARG_CHARS, MAX_AUTH_ARGS, MAX_AUTH_ENV } from "./limits.js";
import {
  MAX_AUTH_METHOD_DESCRIPTION_CHARS,
  MAX_AUTH_METHOD_ID_CHARS,
  MAX_AUTH_METHOD_NAME_CHARS,
  MAX_AUTH_METHODS,
  MAX_INFO_CHARS,
} from "./types.js";

export type AgentIdentity = { name: string | null; version: string | null };

export type Capabilities = {
  loadSession: boolean;
  listSessions: boolean;
  resumeSession: boolean;
  closeSession: boolean;
  images: boolean;
  authStatus: boolean;
  logout: boolean;
};

const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/** A string cut to `max` characters and cleaned; `null` when nothing is left. */
const text = (v: unknown, max: number): string | null => {
  if (typeof v !== "string") return null;
  const out = clean(cut(v, max));
  return out === "" ? null : out;
};

/** `initialize`'s `agentInfo`. */
export function decodeAgentInfo(value: unknown): AgentIdentity {
  if (!isObject(value)) return { name: null, version: null };
  return { name: text(value.name, MAX_INFO_CHARS), version: text(value.version, MAX_INFO_CHARS) };
}

// The three shapes agents use to say a method signs in only in a terminal.
function isTerminal(m: Record<string, unknown>): boolean {
  if (m.type === "terminal") return true;
  const meta = m._meta;
  return isObject(meta) && (Object.hasOwn(meta, "terminal-auth") || meta.type === "terminal");
}

/** A terminal method's `args` and `env`; `null` past a cap or on a value that is not a string. */
function terminalLaunch(
  m: Record<string, unknown>,
): { args: string[]; env: Record<string, string> } | null {
  const args = m.args ?? [];
  const env = m.env ?? {};
  if (!Array.isArray(args) || args.length > MAX_AUTH_ARGS) return null;
  for (const a of args)
    if (typeof a !== "string" || [...a].length > MAX_AUTH_ARG_CHARS) return null;
  if (!isObject(env)) return null;
  const entries = Object.entries(env);
  if (entries.length > MAX_AUTH_ENV) return null;
  const tooLong = (t: string) => [...t].length > MAX_AUTH_ARG_CHARS;
  if (entries.some(([k, v]) => typeof v !== "string" || tooLong(k) || tooLong(v))) return null;
  return {
    args: [...args] as string[],
    env: Object.fromEntries(entries) as Record<string, string>,
  };
}

/** `initialize`'s `authMethods`. */
export function decodeAuthMethods(value: unknown): AuthMethod[] {
  if (!Array.isArray(value)) return [];
  const out: AuthMethod[] = [];
  const seen = new Set<string>();
  for (const m of value) {
    if (out.length >= MAX_AUTH_METHODS) break;
    if (!isObject(m) || typeof m.id !== "string") continue;
    const length = [...m.id].length;
    if (length < 1 || length > MAX_AUTH_METHOD_ID_CHARS || seen.has(m.id)) continue;
    const terminal = isTerminal(m);
    const launch = terminal ? terminalLaunch(m) : { args: [], env: {} };
    if (launch === null) continue;
    seen.add(m.id);
    out.push({
      id: m.id,
      name: text(m.name, MAX_AUTH_METHOD_NAME_CHARS) ?? m.id,
      description: text(m.description, MAX_AUTH_METHOD_DESCRIPTION_CHARS),
      terminal,
      ...launch,
    });
  }
  return out;
}

/** `initialize`'s `agentCapabilities`. */
export function decodeCapabilities(value: unknown): Capabilities {
  const caps = isObject(value) ? value : {};
  const prompt = isObject(caps.promptCapabilities) ? caps.promptCapabilities : {};
  const session = isObject(caps.sessionCapabilities) ? caps.sessionCapabilities : {};
  const auth = isObject(caps.auth) ? caps.auth : {};
  return {
    loadSession: caps.loadSession === true,
    listSessions: isObject(session.list),
    resumeSession: isObject(session.resume),
    closeSession: isObject(session.close),
    images: prompt.image === true,
    authStatus: isObject(auth.status),
    logout: isObject(auth.logout),
  };
}
