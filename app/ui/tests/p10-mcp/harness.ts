// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { type Mock, vi } from "vitest";
import { live, mocks } from "../workspace/helpers";

export type Status = "connected" | "failed" | "needs-auth" | "pending" | "disabled" | "unknown";

export type Row = {
  name: string;
  status: Status;
  source: string | null;
  scope: string | null;
  error: string | null;
  toolCount: number;
  serverVersion: string | null;
};

type FixtureServer = { name: string; status: Status; source?: string; error?: string };
type FixtureStep = {
  session?: string;
  atMs: number;
  frame?: "ready";
  ask?: "status" | "reconnect";
  mcpServers?: FixtureServer[];
  answer?: FixtureServer[];
  name?: string;
};

export const frames = JSON.parse(
  readFileSync(
    new URL("../../../../fixtures/release-1-1/mcp-frames.json", import.meta.url),
    "utf8",
  ),
) as { oneSession: FixtureStep[]; twoSessions: FixtureStep[] };

export const toRow = (s: FixtureServer): Row => ({
  name: s.name,
  status: s.status,
  source: s.source ?? null,
  scope: null,
  error: s.error ?? null,
  toolCount: 0,
  serverVersion: null,
});

export const row = (name: string, status: Status, error: string | null = null): Row => ({
  name,
  status,
  source: null,
  scope: null,
  error,
  toolCount: 0,
  serverVersion: null,
});

const steps = (session: string, pick: (s: FixtureStep) => boolean) =>
  frames.twoSessions.filter((s) => s.session === session && pick(s));

// The owner's case: both sessions report the plugin's server failed; a reconnect in A only.
export const SERVER = frames.twoSessions[0].mcpServers?.[0].name ?? "";
export const readyRows = (session: string) =>
  (steps(session, (s) => s.frame === "ready")[0].mcpServers ?? []).map(toRow);
export const firstAnswer = (session: string) =>
  (steps(session, (s) => s.ask === "status")[0].answer ?? []).map(toRow);
export const answerAfterReconnect = (session: string) =>
  (steps(session, (s) => s.ask === "status")[1].answer ?? []).map(toRow);
export const ERROR_LINE = firstAnswer("A")[0]?.error ?? "";

// Sessions agentList() holds, and what agentMcpStatus answers for each.
export const open = new Map<string, string>();
export const answers = new Map<string, Row[] | Promise<Row[]>>();

export const askMocks = () => {
  open.clear();
  answers.clear();
  mocks.agentList = vi.fn(async () => [...open].map(([key, cwd]) => live(key, cwd, "ready")));
  mocks.agentMcpStatus = vi.fn((key: string) => Promise.resolve(answers.get(key) ?? []));
  mocks.agentMcpReconnect = vi.fn(async () => undefined);
  mocks.agentMcpToggle = vi.fn(async () => undefined);
};

export const statusMock = (): Mock => mocks.agentMcpStatus;

export const askedKeys = (from = 0) =>
  statusMock()
    .mock.calls.slice(from)
    .map((call) => call[0] as string);

export const askCount = () => statusMock().mock.calls.length;

// The extensions wrappers, answered from the same shared mocks as the main api.
export const sharedApiMock = () =>
  new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => mocks[name]?.(...args);
      },
      has: (_t, name: string) => name !== "then" && name !== "__esModule",
    },
  );

type RecheckModule = {
  startRecheck: (now?: () => number) => { recheckAll(): void; stop(): void };
};

// One asker per module instance, whichever caller starts it first: the test or the app.
export const singleRecheck = <M extends RecheckModule>(real: M): M => {
  let handle: ReturnType<M["startRecheck"]> | null = null;
  return {
    ...real,
    startRecheck: (now?: () => number) => {
      handle ??= real.startRecheck(now) as ReturnType<M["startRecheck"]>;
      return handle;
    },
  };
};

// Real turns of the event loop, which fake timers leave alone.
export const settle = async () => {
  for (let i = 0; i < 25; i++)
    // @ts-expect-error the UI's types leave out Node.js
    await new Promise<void>((resolve) => setImmediate(resolve));
};

export const advance = async (ms: number) => {
  await vi.advanceTimersByTimeAsync(ms);
  await settle();
};

export const FAKE_CLOCK = {
  toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"] as (
    | "setTimeout"
    | "clearTimeout"
    | "setInterval"
    | "clearInterval"
    | "Date"
  )[],
};

export type Watch = typeof import("../../src/workspace/mcpWatch");
export type Recheck = typeof import("../../src/workspace/mcpRecheck");

// A fresh store and asker; the api modules load first so their mocks are set up before the asks.
export const fresh = async (): Promise<{ watch: Watch; recheck: Recheck }> => {
  // A module mocked by a factory outlives resetModules; registered again, it loads anew.
  vi.doMock("../../src/workspace/mcpRecheck", async (importOriginal) =>
    singleRecheck(await importOriginal<Recheck>()),
  );
  vi.resetModules();
  await import("../../src/api");
  await import("../../src/extensions/api");
  askMocks();
  const watch = await import("../../src/workspace/mcpWatch");
  const recheck = await import("../../src/workspace/mcpRecheck");
  return { watch, recheck };
};
