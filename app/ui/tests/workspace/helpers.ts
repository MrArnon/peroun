import { type Mock, vi } from "vitest";

export type LiveSession = {
  key: string;
  cwd: string;
  resumeId: string | null;
  agentSessionId: string | null;
  profileId: string | null;
  state: "starting" | "ready" | "running" | "waiting" | "closed";
};

export type AgentEventPayload = {
  sessionKey: string;
  event: { kind: string; [field: string]: unknown };
};

export type PtyInfo = { id: string; sessionId: string; exited: number | null };

export const live = (key: string, cwd: string, state: LiveSession["state"]): LiveSession => ({
  key,
  cwd,
  resumeId: null,
  agentSessionId: null,
  profileId: null,
  state,
});

type Shared = {
  mocks: Record<string, Mock>;
  listeners: { agentEvent: ((p: AgentEventPayload) => void) | null };
};

// Kept on the global object so a suite that resets its modules still reads the mocks the
// freshly imported app calls.
const holder = globalThis as { __perounApiMocks?: Shared };
holder.__perounApiMocks ??= { mocks: {}, listeners: { agentEvent: null } };
const shared: Shared = holder.__perounApiMocks;

export const mocks: Record<string, Mock> = shared.mocks;

export const listeners: Shared["listeners"] = shared.listeners;

export const resetApi = () => {
  listeners.agentEvent = null;
  const resolved = (name: string, value: unknown) => {
    mocks[name] = vi.fn().mockResolvedValue(value);
  };
  resolved("agentStart", "key-new");
  for (const name of [
    "agentPrompt",
    "agentInterrupt",
    "agentSetMode",
    "agentRespond",
    "agentClose",
    "ptyWrite",
    "ptyResize",
    "ptyClose",
  ]) {
    resolved(name, undefined);
  }
  resolved("agentList", []);
  resolved("ptyList", []);
  resolved("knownRepos", []);
  resolved("profilesList", [{ id: "inherit", name: "Use my settings" }]);
  resolved("worktreeRule", null);
  resolved("worktreeCreate", { path: "/tmp/wt", branch: "b" });
  resolved("listSessions", []);
  resolved("searchSessions", []);
  resolved("sessionChildren", []);
  resolved("getTranscript", []);
  resolved("accountSignInUrl", null);
  resolved("indexStatus", {
    indexing: false,
    filesDone: 0,
    filesTotal: 0,
    sessions: 0,
    lastError: null,
  });
  mocks.onAgentEvent = vi.fn((cb: (p: AgentEventPayload) => void) => {
    listeners.agentEvent = cb;
    return () => {};
  });
  mocks.onIndexUpdated = vi.fn(() => () => {});
  mocks.onPtyData = vi.fn(() => Promise.resolve(() => {}));
  mocks.onPtyExit = vi.fn(() => Promise.resolve(() => {}));
};

export const createApiMock = () => {
  resetApi();
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => mocks[name]?.(...args);
      },
      has: (_t, name: string) => name in mocks,
    },
  );
};

export const xtermMock = () => ({
  Terminal: class {
    write = vi.fn();
    open = vi.fn();
    loadAddon = vi.fn();
    dispose = vi.fn();
    onData = () => ({ dispose: vi.fn() });
    onResize = () => ({ dispose: vi.fn() });
    cols = 80;
    rows = 24;
  },
});

export const fitMock = () => ({
  FitAddon: class {
    fit = vi.fn();
  },
});
