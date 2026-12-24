import { type Mock, vi } from "vitest";
import type { McpLive } from "../../../src/agent-types";
import { mocks } from "../../workspace/helpers";

export type JobErrorLike = { code: string; message: string };
export type Outcome = { ok: true; result: unknown } | { ok: false; error: JobErrorLike };

export type ServerRow = {
  name: string;
  transport: "stdio" | "http" | "sse" | "other";
  target: string;
  status:
    | "connected"
    | "failed"
    | "needsAuth"
    | "needsApproval"
    | "pending"
    | "disabled"
    | "notChecked"
    | "unknown";
  detail: string | null;
  scope: "user" | "project" | "local" | "managed" | "plugin" | "other" | null;
  readOnly: boolean;
  inKeychain: boolean;
};

export type Details = {
  name: string;
  scope: "user" | "project" | "local" | "managed" | "plugin" | "other";
  transport: "stdio" | "http" | "sse" | "other";
  command: string | null;
  args: string[];
  url: string | null;
  envNames: string[];
  headerNames: string[];
  inKeychain: boolean;
  status: ServerRow["status"] | null;
  readOnly: boolean;
};

export const server = (
  name: string,
  status: ServerRow["status"],
  over: Partial<ServerRow> = {},
): ServerRow => ({
  name,
  transport: "stdio",
  target: `node /srv/${name}.mjs`,
  status,
  detail: null,
  scope: null,
  readOnly: false,
  inKeychain: false,
  ...over,
});

export const details = (name: string, over: Partial<Details> = {}): Details => ({
  name,
  scope: "user",
  transport: "stdio",
  command: "node",
  args: [`/srv/${name}.mjs`],
  url: null,
  envNames: [],
  headerNames: [],
  inKeychain: false,
  status: "connected",
  readOnly: false,
  ...over,
});

export const liveRow = (name: string, status: McpLive["status"], error: string | null = null) =>
  ({
    name,
    status,
    source: null,
    scope: null,
    error,
    toolCount: 0,
    serverVersion: null,
  }) satisfies McpLive;

export const listResult = (servers: ServerRow[], checkedAtMs = Date.now()): Outcome => ({
  ok: true,
  result: { servers, checkedAtMs },
});

export const deferred = <T>() => {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
};

let folderCount = 0;
// The panel keeps each folder's last check for the app run, so every test uses its own folders.
export const freshFolder = (name = "folder") => `/work/${name}-${++folderCount}`;

export const ext: Record<string, Mock> = {};
export const extListeners: {
  changed: ((c: { what: string }) => void) | null;
} = { changed: null };

export const jobResults = new Map<string, Outcome | Promise<Outcome>>();
export const liveByKey = new Map<string, McpLive[]>();

const defaultOutcome = (id: string): Outcome => {
  if (id.startsWith("job-get:")) return { ok: true, result: details(id.slice("job-get:".length)) };
  if (id === "job-list") return listResult([]);
  if (id === "job-health") return { ok: true, result: [] };
  return { ok: true, result: { message: "" } };
};

export const resetExtApi = () => {
  extListeners.changed = null;
  jobResults.clear();
  liveByKey.clear();
  const resolved = (name: string, value: unknown) => {
    ext[name] = vi.fn().mockResolvedValue(value);
  };
  resolved("extMcpList", "job-list");
  ext.extMcpGet = vi.fn((name: string) => Promise.resolve(`job-get:${name}`));
  resolved("extMcpAdd", "job-add");
  resolved("extMcpRemove", "job-remove");
  resolved("extHealthRun", "job-health");
  resolved("extHealthSettings", { intervalMinutes: 0, commands: {} });
  resolved("extHealthSetInterval", undefined);
  resolved("extHealthWatch", undefined);
  resolved("extHealthPick", null);
  resolved("extHealthSetArgs", undefined);
  resolved("extHealthRemove", undefined);
  resolved("extSessionsInFolder", []);
  resolved("extMcpLogin", { ptyId: "pty-1", hint: null });
  resolved("extFolders", []);
  ext.agentMcpStatus = vi.fn((key: string) => Promise.resolve(liveByKey.get(key) ?? []));
  resolved("agentMcpReconnect", undefined);
  resolved("agentMcpToggle", undefined);
  ext.onExtChanged = vi.fn((cb: (c: { what: string }) => void) => {
    extListeners.changed = cb;
    return () => {};
  });
  ext.onExtJob = vi.fn(() => () => {});
  // Live status calls belong to the extensions wrappers; the aliases keep a stray import honest.
  mocks.agentMcpStatus = ext.agentMcpStatus;
  mocks.agentMcpReconnect = ext.agentMcpReconnect;
  mocks.agentMcpToggle = ext.agentMcpToggle;
};

export const createExtApiMock = () => {
  resetExtApi();
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => ext[name]?.(...args);
      },
      has: (_t, name: string) => name in ext,
    },
  );
};

export const makeJobs = () => {
  const toast = vi.fn();
  const run = vi.fn(async (start: () => Promise<string>): Promise<Outcome> => {
    let id: string;
    try {
      id = await start();
    } catch (error) {
      return { ok: false, error: error as JobErrorLike };
    }
    return await (jobResults.get(id) ?? defaultOutcome(id));
  });
  return { run, toast };
};

export const toastMessages = (toast: Mock) => toast.mock.calls.map((call) => call[0] as string);
