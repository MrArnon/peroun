import type { AgentEvent, AgentResponse, Question } from "../protocol.js";

type Dict = Record<string, unknown>;

export type PermissionResult =
  | { behavior: "allow"; updatedInput: Dict; updatedPermissions?: unknown[] }
  | { behavior: "deny"; message: string };

export type CanUseToolOptions = { signal: AbortSignal; suggestions?: unknown[] };

type Pending = {
  kind: AgentResponse["kind"];
  input: Dict;
  suggestions?: unknown[];
  resolve: (r: PermissionResult) => void;
  cleanup: () => void;
};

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
    const suggestions = options.suggestions?.length ? options.suggestions : undefined;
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

  const respond = (id: string, r: AgentResponse): void => {
    const p = pending.get(id);
    if (!p || p.kind !== r.kind) return;
    pending.delete(id);
    p.cleanup();
    if (r.kind === "question") {
      p.resolve({ behavior: "allow", updatedInput: { ...p.input, answers: r.answers } });
    } else if (r.kind === "plan") {
      p.resolve(
        r.approve
          ? { behavior: "allow", updatedInput: p.input }
          : { behavior: "deny", message: r.feedback || "Plan rejected by the user" },
      );
    } else if (r.decision === "deny") {
      p.resolve({ behavior: "deny", message: r.message || "Denied by the user" });
    } else if (r.decision === "allowAlways" && p.suggestions) {
      p.resolve({ behavior: "allow", updatedInput: p.input, updatedPermissions: p.suggestions });
    } else {
      p.resolve({ behavior: "allow", updatedInput: p.input });
    }
  };

  const cancelAll = (): void => {
    for (const id of [...pending.keys()]) cancel(id);
  };

  return { canUseTool, respond, cancelAll };
}
