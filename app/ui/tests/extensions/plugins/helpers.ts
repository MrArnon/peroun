import { act, screen } from "@testing-library/react";
import { expect, type Mock, vi } from "vitest";

export type Scope = "user" | "project" | "local" | "managed" | "other";

export type Plugin = {
  id: string;
  name: string;
  marketplace: string;
  version: string | null;
  scope: Scope;
  enabled: boolean;
  description: string | null;
  errors: string[];
  update: string | null;
  projectPath: string | null;
};

export type AvailablePlugin = {
  id: string;
  name: string;
  marketplace: string;
  version: string | null;
  description: string | null;
  installed: boolean;
  cost: { everyTurn: number | null; whenInvoked: number | null } | null;
};

export type PluginList = { installed: Plugin[]; available: AvailablePlugin[]; dropped: number };

export type Component = {
  kind: "skill" | "agent" | "command" | "hook" | "mcpServer" | "lspServer" | "other";
  name: string;
  tokens: number | null;
};

export type PluginDetails = { alwaysOn: number | null; components: Component[] };

export type Marketplace = {
  name: string;
  source: string;
  kind: "gitHub" | "git" | "directory" | "file" | "url" | "other";
  plugins: number | null;
};

export type JobError = { code: string; message: string };
export type Outcome = { ok: true; result: unknown } | { ok: false; error: JobError };
export type Changed = { what: "plugins" | "marketplaces" | "mcp" };

export const ok = (result: unknown): Outcome => ({ ok: true, result });
export const fail = (code: string, message: string): Outcome => ({
  ok: false,
  error: { code, message },
});

export const plugin = (name: string, over: Partial<Plugin> = {}): Plugin => ({
  id: `${name}@market`,
  name,
  marketplace: "market",
  version: "1.0.0",
  scope: "user",
  enabled: true,
  description: null,
  errors: [],
  update: null,
  projectPath: null,
  ...over,
});

export const available = (name: string, over: Partial<AvailablePlugin> = {}): AvailablePlugin => ({
  id: `${name}@example-market`,
  name,
  marketplace: "example-market",
  version: "0.1.0",
  description: null,
  installed: false,
  cost: null,
  ...over,
});

export const list = (installed: Plugin[], avail: AvailablePlugin[] = []): PluginList => ({
  installed,
  available: avail,
  dropped: 0,
});

type Respond = (...args: never[]) => Outcome;

// Wrappers that start a job answer with a job id; the fake `jobs.run` resolves that id to the
// outcome its handler gave when the wrapper was called.
const JOB_WRAPPERS = [
  "extPlugins",
  "extPluginDetails",
  "extPluginAction",
  "extMarketplaces",
  "extMarketplaceAction",
] as const;

export const ext: Record<string, Mock> = {};
export const handlers: Record<string, Respond> = {};
export const changedListeners: ((payload: Changed) => void)[] = [];
const outcomes = new Map<string, Outcome>();
let seq = 0;

export const resetExtApi = () => {
  seq = 0;
  outcomes.clear();
  changedListeners.length = 0;
  for (const key of Object.keys(ext)) delete ext[key];
  for (const key of Object.keys(handlers)) delete handlers[key];
  handlers.extPlugins = () => ok(list([]));
  handlers.extPluginDetails = () => ok({ alwaysOn: null, components: [] });
  handlers.extPluginAction = () => ok({ message: "" });
  handlers.extMarketplaces = () => ok([]);
  handlers.extMarketplaceAction = () => ok({ message: "" });
  for (const name of JOB_WRAPPERS) {
    ext[name] = vi.fn((...args: never[]) => {
      seq += 1;
      const id = `job-${seq}`;
      outcomes.set(id, handlers[name](...args));
      return Promise.resolve(id);
    });
  }
  ext.extInstallInTerminal = vi.fn().mockResolvedValue("pty-install");
  ext.extAgentTerminal = vi.fn().mockResolvedValue("pty-agent");
  ext.extFolders = vi.fn().mockResolvedValue([]);
  ext.agentReloadPlugins = vi.fn().mockResolvedValue(reloaded(false));
  ext.onExtChanged = vi.fn((cb: (payload: Changed) => void) => {
    changedListeners.push(cb);
    return () => {
      const at = changedListeners.indexOf(cb);
      if (at >= 0) changedListeners.splice(at, 1);
    };
  });
  ext.onExtJob = vi.fn(() => () => {});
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

export const reloaded = (held: boolean) => ({
  held,
  errorCount: 0,
  mcpAdded: [] as string[],
  mcpRemoved: [] as string[],
});

export const fakeJobs = () => {
  const run = vi.fn(async (start: () => Promise<string>) => {
    try {
      const id = await start();
      return outcomes.get(id) ?? ok({ message: "" });
    } catch (error) {
      return { ok: false, error } as Outcome;
    }
  });
  const toast = vi.fn((_message: string, _tone?: "info" | "error") => {});
  return { run, toast };
};

export type FakeJobs = ReturnType<typeof fakeJobs>;

export const toasted = (jobs: FakeJobs, text: string, tone?: "info" | "error") =>
  jobs.toast.mock.calls.some(
    ([message, t]) => message === text && (tone === undefined || (t ?? "info") === tone),
  );

export const emitChanged = (what: Changed["what"]) =>
  act(() => {
    for (const cb of [...changedListeners]) cb({ what });
  });

export const callsOf = (name: string) => ext[name].mock.calls;

export const isDisabled = (el: Element) =>
  el.hasAttribute("disabled") || el.getAttribute("aria-disabled") === "true";

export const rowOf = (name: string) => {
  const row = screen.getByRole("button", { name }).closest("li");
  if (!row) throw new Error(`no row for ${name}`);
  return row as HTMLElement;
};

const BRAND = /claude|anthropic/i;

export const expectNoBrand = (root: HTMLElement) => {
  expect(root.textContent ?? "").not.toMatch(BRAND);
  for (const el of Array.from(root.querySelectorAll("*"))) {
    for (const attr of ["aria-label", "title", "placeholder", "aria-description"]) {
      expect(el.getAttribute(attr) ?? "").not.toMatch(BRAND);
    }
  }
};

export const deferred = <T>() => {
  let resolve: (value: T) => void = () => {};
  let reject: (reason: unknown) => void = () => {};
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
};
