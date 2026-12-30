import type { AgentEvent } from "../protocol.js";

export function planLimitEvents(m: Record<string, unknown>): AgentEvent[] {
  const type = typeof m.type === "string" ? m.type : "unknown";
  const subtype = typeof m.subtype === "string" ? m.subtype : undefined;
  return [{ kind: "other", type: subtype ? `${type}/${subtype}` : type }];
}

export function accessEvent(_info: unknown, _profileKind: string | null): AgentEvent | null {
  return null;
}
