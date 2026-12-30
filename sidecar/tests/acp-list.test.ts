import { spawn as realSpawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ConnectionDeps, SpawnFn } from "../src/acp/connection.js";
import { describe as describeAgent, listSessions } from "../src/acp/list.js";
import { acquireSlot, runningProcesses, setProcessReporter } from "../src/acp/processes.js";
import {
  MAX_AGENT_PROCESSES,
  MAX_LIST_PAGES,
  MAX_LISTED_SESSIONS,
  MAX_LISTED_TITLE_CHARS,
  MAX_PATH_CHARS,
  TEXT,
} from "../src/acp/types.js";
import type { AgentLaunch, ProcessReport } from "../src/protocol.js";

const FAKE_AGENT = resolve(
  dirname(fileURLToPath(import.meta.url)),
  "../../fixtures/acp/fake-agent.mjs",
);
const WINDOWS = process.platform === "win32";
const FOLDER = WINDOWS ? "C:\\alpha" : "/tmp/alpha";
const SLOW = { timeout: 20_000 };

let dir = "";
let written = 0;

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "peroun-acp-list-"));
});

afterEach(() => {
  setProcessReporter(null);
  rmSync(dir, { recursive: true, force: true });
});

const logPath = () => join(dir, "fake-agent.log");

const agentFor = (scenario: object): AgentLaunch => {
  const path = join(dir, `scenario-${written++}.json`);
  writeFileSync(path, JSON.stringify({ log: logPath(), ...scenario }));
  return { program: process.execPath, args: [FAKE_AGENT, path], name: "fake-agent" };
};

type Received = { method?: string; params?: unknown };
const received = (): Received[] =>
  existsSync(logPath())
    ? readFileSync(logPath(), "utf8")
        .split("\n")
        .filter((line) => line.trim() !== "")
        .map((line) => JSON.parse(line) as { received?: Received })
        .flatMap((entry) => (entry.received ? [entry.received] : []))
    : [];
const listRequests = () => received().filter((m) => m.method === "session/list");

const entry = (sessionId: string, cwd = FOLDER, extra: object = {}) => ({
  sessionId,
  cwd,
  ...extra,
});

const folderOf = (chars: number) =>
  WINDOWS ? `C:\\${"a".repeat(chars - 3)}` : `/tmp/${"a".repeat(chars - 5)}`;

const isAlive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return (e as NodeJS.ErrnoException).code === "EPERM";
  }
};

const watchPids = () => {
  const pids: number[] = [];
  setProcessReporter((r) => {
    if (r.running) pids.push(r.pid);
  });
  return pids;
};

// Runs the fake agent whatever program and platform the listing was given, and plays taskkill.
const redirectedSpawn = (agent: AgentLaunch): SpawnFn =>
  ((file: string, ...rest: unknown[]) => {
    const args = (Array.isArray(rest[0]) ? rest[0] : []) as string[];
    const options = (rest.find((r) => r !== null && typeof r === "object" && !Array.isArray(r)) ??
      {}) as { cwd?: string; env?: NodeJS.ProcessEnv; stdio?: unknown; detached?: boolean };
    if (/taskkill/i.test([file, ...args].join(" "))) {
      const at = args.findIndex((a) => /^\/pid$/i.test(a));
      const pid = Number(args[at + 1]);
      if (pid > 0 && isAlive(pid)) process.kill(pid, "SIGKILL");
      return realSpawn(process.execPath, ["-e", ""], { stdio: "ignore" });
    }
    return realSpawn(process.execPath, agent.args, {
      cwd: options.cwd,
      env: options.env,
      stdio: (options.stdio ?? "pipe") as "pipe",
      detached: options.detached,
      windowsHide: true,
    });
  }) as unknown as SpawnFn;

test("lists_every_page", SLOW, async () => {
  const pages = [
    [
      entry("alpha-1", FOLDER, { title: "First fake", updatedAt: "2026-12-01T10:00:00Z" }),
      entry("alpha-2"),
    ],
    [entry("beta-1", FOLDER, { title: "Second fake" })],
    [entry("gamma-1"), entry("gamma-2", FOLDER, { title: "Last fake" })],
  ];
  const listing = await listSessions(agentFor({ sessions: pages }), dir);
  expect(listing.supported).toBe(true);
  expect(listing.truncated).toBe(false);
  expect(listing.dropped).toBe(0);
  expect(listing.sessions.map((s) => s.sessionId)).toEqual([
    "alpha-1",
    "alpha-2",
    "beta-1",
    "gamma-1",
    "gamma-2",
  ]);
  expect(listing.sessions[0]).toEqual({
    sessionId: "alpha-1",
    cwd: FOLDER,
    title: "First fake",
    updatedMs: Date.UTC(2026, 11, 1, 10, 0, 0),
  });
  expect(listing.sessions[1]).toEqual({
    sessionId: "alpha-2",
    cwd: FOLDER,
    title: null,
    updatedMs: null,
  });
  expect(listRequests().map((m) => m.params)).toEqual([{}, { cursor: "1" }, { cursor: "2" }]);
});

test("pages_and_sessions_are_capped", SLOW, async () => {
  const pages = Array.from({ length: MAX_LIST_PAGES + 1 }, (_, n) => [entry(`page-${n}`)]);
  const paged = await listSessions(agentFor({ sessions: pages }), dir);
  expect(paged.truncated).toBe(true);
  expect(paged.sessions.map((s) => s.sessionId)).toEqual(
    pages.slice(0, MAX_LIST_PAGES).map((p) => p[0]?.sessionId),
  );
  expect(listRequests()).toHaveLength(MAX_LIST_PAGES);

  const many = Array.from({ length: MAX_LISTED_SESSIONS + 1 }, (_, n) => entry(`s-${n}`));
  const capped = await listSessions(agentFor({ sessions: [many] }), dir);
  expect(capped.truncated).toBe(true);
  expect(capped.sessions).toHaveLength(MAX_LISTED_SESSIONS);
  expect(capped.sessions[0]?.sessionId).toBe("s-0");
  expect(capped.sessions.at(-1)?.sessionId).toBe(`s-${MAX_LISTED_SESSIONS - 1}`);
});

test("bad_ids_and_folders_are_dropped", SLOW, async () => {
  const longestId = `a${"b".repeat(127)}`;
  const sessions = [
    entry("alpha-1", FOLDER, { title: "Kept first" }),
    entry("alpha 2"),
    entry(`a${"b".repeat(128)}`),
    entry("alpha-3", "alpha/relative"),
    entry("alpha-4", "\\\\host\\share\\x"),
    entry("alpha-5", "\\\\?\\UNC\\host\\x"),
    entry("alpha-6", "\\\\.\\pipe\\x"),
    entry("alpha-7", "//host/x"),
    entry("alpha-1", FOLDER, { title: "Repeated" }),
    entry(longestId),
    entry("beta-1"),
  ];
  const listing = await listSessions(agentFor({ sessions: [sessions] }), dir);
  expect(listing.dropped).toBe(8);
  expect(listing.sessions.map((s) => s.sessionId)).toEqual(["alpha-1", longestId, "beta-1"]);
  expect(listing.sessions[0]?.title).toBe("Kept first");

  const platformCases = [
    entry("drive-1", "C:\\alpha"),
    entry("rooted-1", "\\alpha"),
    entry("nt-1", "\\??\\C:\\x"),
    entry("slash-1", "/tmp/x"),
  ];
  const agent = agentFor({ sessions: [platformCases] });

  const onWindows = await listSessions({ ...agent, program: "C:\\fake\\fake-agent.exe" }, dir, {
    platform: "win32",
    systemRoot: "C:\\Windows",
    spawn: redirectedSpawn(agent),
  });
  expect(onWindows.sessions.map((s) => s.sessionId)).toEqual(["drive-1"]);
  expect(onWindows.sessions[0]?.cwd).toBe("C:\\alpha");
  expect(onWindows.dropped).toBe(3);

  const elsewhere = await listSessions({ ...agent, program: "/fake/bin/fake-agent" }, dir, {
    platform: "linux",
    spawn: redirectedSpawn(agent),
  });
  expect(elsewhere.sessions.map((s) => s.sessionId)).toEqual(["slash-1"]);
  expect(elsewhere.sessions[0]?.cwd).toBe("/tmp/x");
  expect(elsewhere.dropped).toBe(3);
});

test("listed_titles_are_capped", SLOW, async () => {
  const sessions = [
    entry("title-1", FOLDER, { title: "x".repeat(MAX_LISTED_TITLE_CHARS) }),
    entry("title-2", FOLDER, { title: "y".repeat(MAX_LISTED_TITLE_CHARS + 1) }),
    entry("title-3", FOLDER, { title: "" }),
    entry("title-4", FOLDER, { title: "Fake\u0000 title\u001b" }),
    entry("folder-1", folderOf(MAX_PATH_CHARS)),
    entry("folder-2", folderOf(MAX_PATH_CHARS + 1)),
  ];
  const listing = await listSessions(agentFor({ sessions: [sessions] }), dir);
  const titles = Object.fromEntries(listing.sessions.map((s) => [s.sessionId, s.title]));
  expect(titles["title-1"]).toBe("x".repeat(MAX_LISTED_TITLE_CHARS));
  expect(titles["title-2"]).toBe("y".repeat(MAX_LISTED_TITLE_CHARS));
  expect(titles["title-3"]).toBeNull();
  expect(titles["title-4"]).toBe("Fake title");
  expect(listing.sessions.map((s) => s.sessionId)).toEqual([
    "title-1",
    "title-2",
    "title-3",
    "title-4",
    "folder-1",
  ]);
  expect(listing.sessions.at(-1)?.cwd).toBe(folderOf(MAX_PATH_CHARS));
  expect(listing.dropped).toBe(1);
});

test("dates_are_parsed_or_null", SLOW, async () => {
  const sessions = [
    entry("date-1", FOLDER, { updatedAt: "2026-12-01T10:00:00+02:00" }),
    entry("date-2", FOLDER, { updatedAt: "2026-12-03" }),
    entry("date-3", FOLDER, { updatedAt: "not a fake date" }),
    entry("date-4"),
  ];
  const listing = await listSessions(agentFor({ sessions: [sessions] }), dir);
  expect(listing.sessions.map((s) => s.updatedMs)).toEqual([
    Date.UTC(2026, 11, 1, 8, 0, 0),
    Date.UTC(2026, 11, 3),
    null,
    null,
  ]);
  expect(listing.dropped).toBe(0);
});

test("agents_that_do_not_list_say_so", SLOW, async () => {
  const agent = agentFor({
    initialize: {
      protocolVersion: 1,
      agentCapabilities: { loadSession: true, sessionCapabilities: { resume: {} } },
      agentInfo: { name: "beta-agent", version: "9.9.9" },
    },
    sessions: [[entry("alpha-1")]],
  });
  const listing = await listSessions(agent, dir);
  expect(listing).toEqual({ supported: false, sessions: [], truncated: false, dropped: 0 });
  expect(received().some((m) => m.method === "initialize")).toBe(true);
  expect(listRequests()).toEqual([]);
});

test("listing_has_a_time_limit", SLOW, async () => {
  const pages = [[entry("alpha-1"), entry("alpha-2")], [entry("beta-1")]];
  // One clock for the whole listing: the first page arrives in time, the second after it.
  const partial = await listSessions(
    agentFor({ sessions: pages, delayMs: { "session/list": 200 } }),
    dir,
    { timeouts: { list: 300 } },
  );
  expect(partial.truncated).toBe(true);
  expect(partial.sessions.map((s) => s.sessionId)).toEqual(["alpha-1", "alpha-2"]);

  const late = listSessions(agentFor({ sessions: pages, delayMs: { "session/list": 500 } }), dir, {
    timeouts: { list: 300 },
  });
  await expect(late).rejects.toThrow(TEXT.cannotList(""));
});

test("listing_shares_the_process_cap", SLOW, async () => {
  const agent = agentFor({ sessions: [[entry("alpha-1")]] });
  const releases = Array.from({ length: MAX_AGENT_PROCESSES }, () => acquireSlot());
  const spawn = vi.fn(realSpawn);
  try {
    expect(releases.every((r) => r !== null)).toBe(true);
    await expect(listSessions(agent, dir, { spawn: spawn as unknown as SpawnFn })).rejects.toThrow(
      TEXT.tooManyAgents,
    );
    expect(spawn).not.toHaveBeenCalled();
  } finally {
    for (const release of releases) release?.();
  }

  const reports: ProcessReport[] = [];
  setProcessReporter((r) => reports.push(r));
  const listing = await listSessions(agent, dir);
  expect(listing.sessions.map((s) => s.sessionId)).toEqual(["alpha-1"]);
  expect(reports).toHaveLength(2);
  const [start, end] = reports;
  expect(start?.running).toBe(true);
  expect(start?.pid).toBeGreaterThan(0);
  expect(end).toEqual({ pid: start?.pid, startMs: start?.startMs, running: false });
  expect(runningProcesses()).toBe(0);
});

test("the_process_is_always_stopped", SLOW, async () => {
  const fastStop: ConnectionDeps = { timeouts: { stopStep: 200 } };
  const cases: Array<() => Promise<unknown>> = [
    () =>
      listSessions(agentFor({ sessions: [[entry("alpha-1")]], ignoreEof: true }), dir, fastStop),
    () => describeAgent(agentFor({ ignoreEof: true }), dir, fastStop),
    () =>
      expect(
        listSessions(
          agentFor({ errors: { "session/list": { code: -32603, message: "Fake list failure" } } }),
          dir,
        ),
      ).rejects.toThrow(TEXT.cannotList("Fake list failure")),
    () =>
      expect(
        describeAgent(
          agentFor({ errors: { initialize: { code: -32603, message: "Fake init failure" } } }),
          dir,
        ),
      ).rejects.toThrow("Fake init failure"),
    () =>
      expect(
        listSessions(agentFor({ delayMs: { initialize: 500 } }), dir, {
          timeouts: { initialize: 300 },
        }),
      ).rejects.toThrow(),
    () => Promise.allSettled([listSessions(agentFor({ exitOn: "initialize" }), dir)]),
    () => Promise.allSettled([describeAgent(agentFor({ exitOn: "initialize" }), dir)]),
  ];
  for (const run of cases) {
    const pids = watchPids();
    await run();
    expect(pids).toHaveLength(1);
    expect(isAlive(pids[0] as number)).toBe(false);
    expect(runningProcesses()).toBe(0);
  }
});

test("describe_reports_capabilities", SLOW, async () => {
  const full = await describeAgent(
    agentFor({
      initialize: {
        protocolVersion: 1,
        agentCapabilities: {
          loadSession: true,
          promptCapabilities: { image: true, audio: false, embeddedContext: false },
          sessionCapabilities: { list: {}, resume: {}, close: {} },
        },
        authMethods: [
          { id: "fake-login", name: "Fake login", description: "Opens a fake page" },
          { id: "fake-terminal", name: "Fake terminal", type: "terminal", args: ["--login"] },
        ],
        agentInfo: { name: "beta-agent", version: "9.9.9" },
      },
    }),
    dir,
  );
  expect(full).toEqual({
    protocolVersion: 1,
    name: "beta-agent",
    version: "9.9.9",
    loadSession: true,
    listSessions: true,
    resumeSession: true,
    closeSession: true,
    images: true,
    authMethods: [
      {
        id: "fake-login",
        name: "Fake login",
        description: "Opens a fake page",
        terminal: false,
        args: [],
        env: {},
      },
      {
        id: "fake-terminal",
        name: "Fake terminal",
        description: null,
        terminal: true,
        args: ["--login"],
        env: {},
      },
    ],
    authStatus: false,
    logout: false,
  });

  const empty = await describeAgent(agentFor({ initialize: { protocolVersion: 1 } }), dir);
  expect(empty).toEqual({
    protocolVersion: 1,
    name: null,
    version: null,
    loadSession: false,
    listSessions: false,
    resumeSession: false,
    closeSession: false,
    images: false,
    authMethods: [],
    authStatus: false,
    logout: false,
  });
});

test("describe_has_a_time_limit", SLOW, async () => {
  const pids = watchPids();
  await expect(
    describeAgent(agentFor({ delayMs: { initialize: 500 } }), dir, {
      timeouts: { initialize: 300 },
    }),
  ).rejects.toThrow(TEXT.notInTime("initialize"));
  expect(pids).toHaveLength(1);
  expect(isAlive(pids[0] as number)).toBe(false);
  expect(runningProcesses()).toBe(0);
});
