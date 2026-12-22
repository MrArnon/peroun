import { query } from "@anthropic-ai/claude-agent-sdk";
import type { AgentBackend, AgentSession } from "../backend.js";
import type { AgentEvent, PermissionMode, StartParams } from "../protocol.js";
import { createMapState, mapMessage } from "./map.js";
import { createRequestBridge } from "./requests.js";

type SdkQuery = AsyncIterable<unknown> & {
  interrupt(): Promise<void>;
  setPermissionMode(mode: PermissionMode): Promise<void>;
  close(): void;
};

export type QueryFn = (args: { prompt: AsyncIterable<unknown>; options: object }) => SdkQuery;

function childEnv(extra: Record<string, string> | undefined): Record<string, string | undefined> {
  const env: Record<string, string | undefined> = {};
  for (const [k, v] of Object.entries(process.env)) {
    if (k === "CLAUDECODE" || (k.startsWith("CLAUDE_CODE_") && k !== "CLAUDE_CONFIG_DIR")) continue;
    env[k] = v;
  }
  return { ...env, ...extra };
}

function createInputQueue() {
  const items: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let ended = false;
  return {
    push(m: unknown) {
      if (ended) return;
      if (waiter) {
        const w = waiter;
        waiter = undefined;
        w({ value: m, done: false });
      } else items.push(m);
    },
    end() {
      ended = true;
      const w = waiter;
      waiter = undefined;
      w?.({ value: undefined, done: true });
    },
    iterable: {
      [Symbol.asyncIterator]() {
        return {
          next: (): Promise<IteratorResult<unknown>> => {
            if (items.length > 0) return Promise.resolve({ value: items.shift(), done: false });
            if (ended) return Promise.resolve({ value: undefined, done: true });
            return new Promise((resolve) => {
              waiter = resolve;
            });
          },
        };
      },
    } as AsyncIterable<unknown>,
  };
}

export function createClaudeBackend(queryFn: QueryFn = query as unknown as QueryFn): AgentBackend {
  return {
    async start(p: StartParams, emit: (e: AgentEvent) => void): Promise<AgentSession> {
      const bridge = createRequestBridge(emit);
      const input = createInputQueue();
      let closed = false;
      const emitClosed = (reason: string) => {
        if (closed) return;
        closed = true;
        bridge.cancelAll();
        emit({ kind: "closed", reason });
      };

      const options = {
        pathToClaudeCodeExecutable: p.claudePath,
        settingSources: ["user", "project", "local"],
        cwd: p.cwd,
        includePartialMessages: true,
        canUseTool: bridge.canUseTool,
        env: childEnv(p.env),
        ...(p.resumeId ? { resume: p.resumeId } : {}),
        ...(p.permissionMode ? { permissionMode: p.permissionMode } : {}),
        ...(p.settings ? { settings: p.settings } : {}),
      };
      const q = queryFn({ prompt: input.iterable, options });

      void (async () => {
        const state = createMapState();
        try {
          for await (const m of q) {
            if (closed) break;
            for (const e of mapMessage(m, state)) emit(e);
          }
          emitClosed("session ended");
        } catch (err) {
          if (closed) return;
          const message = err instanceof Error ? err.message : String(err);
          emit({ kind: "error", message });
          emitClosed(message);
        }
      })();

      return {
        async prompt(text) {
          input.push({
            type: "user",
            message: { role: "user", content: text },
            parent_tool_use_id: null,
            origin: { kind: "human" },
          });
        },
        async interrupt() {
          bridge.cancelAll();
          await q.interrupt();
        },
        async setMode(mode) {
          await q.setPermissionMode(mode);
          emit({ kind: "modeChanged", mode });
        },
        respond: (id, r) => bridge.respond(id, r),
        async close() {
          if (closed) return;
          bridge.cancelAll();
          input.end();
          q.close();
          emitClosed("closed by user");
        },
      };
    },
  };
}
