import type { AgentEvent, AgentResponse } from "../protocol.js";
import { isObject } from "./decode.js";
import { clean, cut } from "./limits.js";
import {
  MAX_OPEN_PERMISSIONS,
  MAX_OPTION_ID_CHARS,
  MAX_PERMISSION_OPTION_NAME_CHARS,
  MAX_PERMISSION_OPTIONS,
  TEXT,
} from "./types.js";

type Kind = "allow_once" | "allow_always" | "reject_once" | "reject_always";
type PermissionOption = { optionId: string; name: string; kind: Kind };
type Decision = Extract<AgentResponse, { kind: "permission" }>["decision"];
type Outcome = { outcome: { outcome: "cancelled" } | { outcome: "selected"; optionId: string } };

const KINDS: ReadonlySet<string> = new Set([
  "allow_once",
  "allow_always",
  "reject_once",
  "reject_always",
]);
const CANCELLED: Outcome = { outcome: { outcome: "cancelled" } };

const DENY: Kind[] = ["reject_once", "reject_always"];

/** The kinds a decision may answer, in order; a one-time allow never widens to always. */
const WANTED: ReadonlyMap<Decision, Kind[]> = new Map<Decision, Kind[]>([
  ["allowOnce", ["allow_once"]],
  ["allowAlways", ["allow_always", "allow_once"]],
  ["deny", DENY],
]);

function decodeOptions(v: unknown): PermissionOption[] {
  if (!Array.isArray(v)) return [];
  const out: PermissionOption[] = [];
  for (const o of v.slice(0, MAX_PERMISSION_OPTIONS)) {
    if (!isObject(o) || typeof o.optionId !== "string" || o.optionId === "") continue;
    // Sent back whole, so a longer id is left out, never cut.
    if (o.optionId.length > MAX_OPTION_ID_CHARS) continue;
    if (typeof o.kind !== "string" || !KINDS.has(o.kind)) continue;
    const name =
      typeof o.name === "string" ? clean(cut(o.name, MAX_PERMISSION_OPTION_NAME_CHARS)) : "";
    out.push({ optionId: o.optionId, name, kind: o.kind as Kind });
  }
  return out;
}

function pickKinds(options: PermissionOption[], kinds: Kind[]): Outcome | null {
  for (const kind of kinds) {
    const found = options.find((o) => o.kind === kind);
    if (found) return { outcome: { outcome: "selected", optionId: found.optionId } };
  }
  return null;
}

/** The option for `decision`; `refused` when a one-time allow had to be answered as a deny. */
function pickOption(
  options: PermissionOption[],
  decision: Decision,
): { outcome: Outcome; refused: boolean } {
  const picked = pickKinds(options, WANTED.get(decision) ?? DENY);
  if (picked) return { outcome: picked, refused: false };
  if (decision !== "allowOnce") return { outcome: CANCELLED, refused: false };
  // A request with no allow at all never showed an allow, so the answer is stale: cancel it.
  const offeredAllow = options.some((o) => o.kind === "allow_always");
  return { outcome: (offeredAllow && pickKinds(options, DENY)) || CANCELLED, refused: true };
}

type Open = { options: PermissionOption[]; answer(o: Outcome): void };
type Shape = { name: string; input: Record<string, unknown> };

export type Requests = {
  /** Answers `session/request_permission` once the owner decides, or `cancelled`. */
  ask(params: unknown, sessionId: string | null): Promise<Outcome>;
  respond(requestId: string, r: AgentResponse): void;
  /** Answers every open request `cancelled`. */
  cancelAll(): void;
};

/** The permission bridge: the agent's requests become cards, the owner's answers options. */
export function createRequests(
  push: (e: AgentEvent) => void,
  shape: (toolCall: unknown) => Shape,
): Requests {
  const open = new Map<string, Open>();
  let next = 0;
  return {
    async ask(params, sessionId) {
      if (!isObject(params) || sessionId === null || params.sessionId !== sessionId)
        return CANCELLED;
      const options = decodeOptions(params.options);
      if (options.length === 0 || open.size >= MAX_OPEN_PERMISSIONS) return CANCELLED;
      const requestId = `p-${++next}`;
      const { name, input } = shape(params.toolCall);
      return new Promise<Outcome>((answer) => {
        open.set(requestId, { options, answer });
        push({
          kind: "permissionRequest",
          requestId,
          toolName: name,
          input,
          canAllowAlways: options.some((o) => o.kind === "allow_always"),
          ...(options.some((o) => o.kind === "allow_once") ? {} : { canAllowOnce: false }),
        });
      });
    },
    respond(requestId, r) {
      if (r.kind !== "permission") return;
      const o = open.get(requestId);
      if (!o) return;
      open.delete(requestId);
      const { outcome, refused } = pickOption(o.options, r.decision);
      o.answer(outcome);
      if (refused) push({ kind: "notice", text: TEXT.noAllowOnce });
    },
    cancelAll() {
      const all = [...open.entries()];
      open.clear();
      for (const [requestId, o] of all) {
        o.answer(CANCELLED);
        push({ kind: "requestCancelled", requestId });
      }
    },
  };
}
