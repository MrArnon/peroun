import type { AuthMethod } from "../protocol.js";
import { clean, cut } from "./limits.js";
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
    seen.add(m.id);
    out.push({
      id: m.id,
      name: text(m.name, MAX_AUTH_METHOD_NAME_CHARS) ?? m.id,
      description: text(m.description, MAX_AUTH_METHOD_DESCRIPTION_CHARS),
      terminal: isTerminal(m),
      args: [],
      env: {},
    });
  }
  return out;
}

/** `initialize`'s `agentCapabilities`. */
export function decodeCapabilities(value: unknown): Capabilities {
  const caps = isObject(value) ? value : {};
  const prompt = isObject(caps.promptCapabilities) ? caps.promptCapabilities : {};
  const session = isObject(caps.sessionCapabilities) ? caps.sessionCapabilities : {};
  return {
    loadSession: caps.loadSession === true,
    listSessions: isObject(session.list),
    resumeSession: isObject(session.resume),
    closeSession: isObject(session.close),
    images: prompt.image === true,
  };
}
