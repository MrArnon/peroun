import {
  type AgentEvent,
  type AgentResponse,
  isPermissionMode,
  type Question,
} from "../protocol.js";

type Dict = Record<string, unknown>;

export type PermissionResult =
  | { behavior: "allow"; updatedInput: Dict; updatedPermissions?: unknown[] }
  | { behavior: "deny"; message: string };

export type CanUseToolOptions = {
  signal: AbortSignal;
  suggestions?: unknown[];
  suppressAlwaysAllowRule?: boolean;
  autoModeUnchecked?: boolean;
  decisionReason?: string;
  title?: string;
};

type Pending = {
  kind: AgentResponse["kind"];
  input: Dict;
  suggestions?: unknown[];
  resolve: (r: PermissionResult) => void;
  cleanup: () => void;
};

const REJECTED = "Response not recognized";

/**
 * Drops mode suggestions Peroun never applies: a mode it never sets, such as bypassPermissions,
 * or one written anywhere but this session, which would change the user's own Claude settings.
 */
export function allowedSuggestions(suggestions: unknown[] | undefined): unknown[] | undefined {
  const kept = (suggestions ?? []).filter((s) => {
    const d = s as Dict | null;
    if (!(d && typeof d === "object" && d.type === "setMode")) return true;
    return isPermissionMode(d.mode) && d.destination === "session";
  });
  return kept.length > 0 ? kept : undefined;
}
const CANCELLED = "Request cancelled";

export function createRequestBridge(emit: (e: AgentEvent) => void) {
  const pending = new Map<string, Pending>();
  let counter = 0;

  const cancel = (id: string): void => {
    const p = pending.get(id);
    if (!p) return;
    pending.delete(id);
    p.cleanup();
    p.resolve({ behavior: "deny", message: CANCELLED });
    emit({ kind: "requestCancelled", requestId: id });
  };

  const canUseTool = (
    toolName: string,
    rawInput: unknown,
    options: CanUseToolOptions,
  ): Promise<PermissionResult> => {
    const input = (typeof rawInput === "object" && rawInput !== null ? rawInput : {}) as Dict;
    const { signal } = options;
    if (signal.aborted) return Promise.resolve({ behavior: "deny", message: CANCELLED });
    const id = `req-${++counter}`;
    // An allow without auto mode's check covers this call only, so it gets no lasting rule.
    const unchecked = options.autoModeUnchecked === true;
    const suggestions =
      options.suppressAlwaysAllowRule !== true && !unchecked
        ? allowedSuggestions(options.suggestions)
        : undefined;
    const reason = options.decisionReason || options.title || undefined;
    return new Promise((resolve) => {
      const onAbort = () => cancel(id);
      signal.addEventListener("abort", onAbort, { once: true });
      let kind: AgentResponse["kind"] = "permission";
      let event: AgentEvent;
      if (toolName === "AskUserQuestion") {
        kind = "question";
        event = {
          kind: "questionRequest",
          requestId: id,
          questions: (Array.isArray(input.questions) ? input.questions : []) as Question[],
        };
      } else if (toolName === "ExitPlanMode") {
        kind = "plan";
        event = {
          kind: "planRequest",
          requestId: id,
          plan: typeof input.plan === "string" ? input.plan : "",
        };
      } else {
        event = {
          kind: "permissionRequest",
          requestId: id,
          toolName,
          input,
          canAllowAlways: suggestions !== undefined,
          ...(reason ? { reason } : {}),
          ...(unchecked ? { autoModeUnchecked: true } : {}),
        };
      }
      pending.set(id, {
        kind,
        input,
        suggestions,
        resolve,
        cleanup: () => signal.removeEventListener("abort", onAbort),
      });
      emit(event);
    });
  };

  const isAnswers = (v: unknown): v is Record<string, string> =>
    typeof v === "object" &&
    v !== null &&
    !Array.isArray(v) &&
    Object.values(v).every((x) => typeof x === "string");

  const respond = (id: string, raw: AgentResponse): void => {
    const p = pending.get(id);
    if (!p) return;
    pending.delete(id);
    p.cleanup();
    const r = raw as Record<string, unknown>;
    const text = (v: unknown, fallback: string) => (typeof v === "string" && v ? v : fallback);
    if (r.kind !== p.kind) {
      p.resolve({ behavior: "deny", message: REJECTED });
    } else if (p.kind === "question") {
      p.resolve(
        isAnswers(r.answers)
          ? { behavior: "allow", updatedInput: { ...p.input, answers: r.answers } }
          : { behavior: "deny", message: REJECTED },
      );
    } else if (p.kind === "plan") {
      p.resolve(
        r.approve === true
          ? { behavior: "allow", updatedInput: p.input }
          : { behavior: "deny", message: text(r.feedback, "Plan rejected by the user") },
      );
    } else if (r.decision === "allowOnce" || (r.decision === "allowAlways" && !p.suggestions)) {
      p.resolve({ behavior: "allow", updatedInput: p.input });
    } else if (r.decision === "allowAlways") {
      p.resolve({ behavior: "allow", updatedInput: p.input, updatedPermissions: p.suggestions });
    } else {
      p.resolve({
        behavior: "deny",
        message: r.decision === "deny" ? text(r.message, "Denied by the user") : REJECTED,
      });
    }
  };

  const cancelAll = (): void => {
    for (const id of [...pending.keys()]) cancel(id);
  };

  return { canUseTool, respond, cancelAll };
}
