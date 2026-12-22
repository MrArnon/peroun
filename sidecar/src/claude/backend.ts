import { execFile } from "node:child_process";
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

const AUTH_ENV = new Set(["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_CUSTOM_HEADERS"]);

const MIN_SETTINGS_ON_STDIN = [2, 1, 327];

export type VersionFn = (claudePath: string) => Promise<string | null>;

function claudeVersion(claudePath: string): Promise<string | null> {
  return new Promise((resolve) => {
    execFile(claudePath, ["--version"], { timeout: 10_000 }, (err, stdout) =>
      resolve(err ? null : stdout.trim()),
    );
  });
}

function tooOld(version: string | null): boolean {
  const m = version?.match(/(\d+)\.(\d+)\.(\d+)/);
  if (!m) return false;
  const got = [Number(m[1]), Number(m[2]), Number(m[3])];
  for (let i = 0; i < 3; i++) {
    const want = MIN_SETTINGS_ON_STDIN[i] ?? 0;
    if ((got[i] ?? 0) !== want) return (got[i] ?? 0) < want;
  }
  return false;
}

function childEnv(
  extra: Record<string, string> | undefined,
  stripAuth: boolean,
): Record<string, string | undefined> {
  const env: Record<string, string | undefined> = {};
  for (const [k, v] of Object.entries(process.env)) {
    const name = process.platform === "win32" ? k.toUpperCase() : k;
    if (name === "CLAUDECODE" || name.startsWith("CLAUDE_CODE_")) continue;
    if (stripAuth && AUTH_ENV.has(name)) continue;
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

export function createClaudeBackend(
  queryFn: QueryFn = query as unknown as QueryFn,
  versionFn: VersionFn = claudeVersion,
): AgentBackend {
  return {
    async start(p: StartParams, emit: (e: AgentEvent) => void): Promise<AgentSession> {
      if (p.settings) {
        const version = await versionFn(p.claudePath);
        if (tooOld(version)) {
          throw new Error(
            `Claude Code ${version} is too old for connection profiles; update to 2.1.327 or newer`,
          );
        }
      }
      const bridge = createRequestBridge(emit);
      const input = createInputQueue();
      let closed = false;
      const emitClosed = (reason: string) => {
        if (closed) return;
        closed = true;
        bridge.cancelAll();
        input.end();
        emit({ kind: "closed", reason });
      };

      const assertOpen = () => {
        if (closed) throw new Error("session is closed");
      };

      const options = {
        pathToClaudeCodeExecutable: p.claudePath,
        settingSources: ["user", "project", "local"],
        cwd: p.cwd,
        includePartialMessages: true,
        canUseTool: bridge.canUseTool,
        env: childEnv(p.env, p.stripAuthEnv === true),
        ...(p.resumeId ? { resume: p.resumeId } : {}),
        ...(p.permissionMode ? { permissionMode: p.permissionMode } : {}),
        ...(p.settings ? { settings: p.settings, settingsDelivery: "initialize" } : {}),
      };
      const state = createMapState();
      const q = queryFn({ prompt: input.iterable, options });

      void (async () => {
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
          assertOpen();
          input.push({
            type: "user",
            message: { role: "user", content: text },
            parent_tool_use_id: null,
            origin: { kind: "human" },
          });
        },
        async interrupt() {
          assertOpen();
          bridge.cancelAll();
          await q.interrupt();
        },
        async setMode(mode) {
          assertOpen();
          await q.setPermissionMode(mode);
          state.mode = mode;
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
