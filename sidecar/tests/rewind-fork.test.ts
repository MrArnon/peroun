import { readFileSync } from "node:fs";
import { afterEach, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import {
  forkPoint,
  MAX_REWIND_FILES,
  type SessionEntry,
  type SessionFns,
  toRewindResult,
} from "../src/claude/checkpoints.js";
import { cleanLine } from "../src/clean.js";
import { createServer } from "../src/server.js";

type Dict = Record<string, unknown>;
type Msg = {
  id?: number;
  method?: string;
  params?: { event?: { kind?: string } };
  result?: unknown;
  error?: { code: number; message: string };
};

const fixture = (path: string): unknown =>
  JSON.parse(readFileSync(new URL(`../../fixtures/sdk/${path}`, import.meta.url), "utf8"));

const AGENT_ID = "5e550000-0000-4000-8000-0000000000aa";
const FORK_ID = "f0000000-0000-4000-8000-0000000000f1";
const U1 = "aaaaaaaa-0000-4000-8000-000000000001";
const A1 = "bbbbbbbb-0000-4000-8000-000000000001";
const U2 = "aaaaaaaa-0000-4000-8000-000000000002";
const A2 = "bbbbbbbb-0000-4000-8000-000000000002";
const MSG = "cccccccc-0000-4000-8000-000000000001";

const fourEntries: SessionEntry[] = [
  { type: "user", uuid: U1, message: { role: "user", content: "first" } },
  { type: "assistant", uuid: A1, message: { role: "assistant", content: [] } },
  { type: "user", uuid: U2, message: { role: "user", content: "second" } },
  { type: "assistant", uuid: A2, message: { role: "assistant", content: [] } },
];

const ends: (() => void)[] = [];

const makeQuery = (methods: Dict) => {
  let options: Dict = {};
  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let done = false;
  const flush = () => {
    if (!waiter) return;
    const w = waiter;
    if (queue.length > 0) {
      waiter = undefined;
      w({ value: queue.shift(), done: false });
    } else if (done) {
      waiter = undefined;
      w({ value: undefined, done: true });
    }
  };
  ends.push(() => {
    done = true;
    flush();
  });
  const queryFn = ({ prompt, options: o }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    options = o;
    void (async () => {
      for await (const _ of prompt) {
        // drain
      }
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]() {
        return {
          next: () =>
            new Promise<IteratorResult<unknown>>((resolve) => {
              waiter = resolve;
              flush();
            }),
          return: async () => ({ value: undefined, done: true as const }),
        };
      },
      interrupt: async () => {},
      setPermissionMode: async () => {},
      close: () => {},
      ...methods,
    };
  };
  const push = (m: unknown) => {
    queue.push(m);
    flush();
  };
  return { queryFn, options: () => options, push };
};

const init = (sessionId: string) => ({
  type: "system",
  subtype: "init",
  session_id: sessionId,
  model: "model-x",
  cwd: "/private/tmp/work",
  permissionMode: "default",
  mcp_servers: [],
  slash_commands: [],
});

const fakeSessions = (
  messages: unknown,
  fork: (
    id: string,
    o: { dir: string; upToMessageId: string },
  ) => Promise<{ sessionId: string }> = async () => ({ sessionId: FORK_ID }),
) => {
  const reads: [string, Dict][] = [];
  const forks: [string, Dict][] = [];
  const fns: SessionFns = {
    getSessionMessages: async (id, o) => {
      reads.push([id, o]);
      return messages as SessionEntry[];
    },
    forkSession: async (id, o) => {
      forks.push([id, o]);
      return fork(id, o);
    },
  };
  return { fns, reads, forks };
};

const open = async (
  methods: Dict = {},
  sessions: SessionFns = fakeSessions([]).fns,
  ready: string | null = AGENT_ID,
) => {
  const q = makeQuery(methods);
  const lines: string[] = [];
  const backend = createClaudeBackend(
    q.queryFn as never,
    async () => "2.1.400",
    async () => ({ model: null, effort: null, mode: null }),
    {},
    "darwin",
    sessions,
  );
  const server = createServer(backend, (l) => lines.push(l));
  const out = () => lines.map((l) => JSON.parse(l) as Msg);
  let next = 1;
  const call = async (method: string, params: Dict): Promise<Msg> => {
    const id = next++;
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    return vi.waitFor(() => {
      const found = out().find((m) => m.id === id);
      if (!found) throw new Error(`no reply for ${id}`);
      return found;
    });
  };
  const started = await call("session/start", {
    sessionKey: "k1",
    cwd: "/tmp/work",
    claudePath: "/opt/agent/bin/agent",
  });
  expect(started.error).toBeUndefined();
  if (ready !== null) {
    q.push(init(ready));
    await vi.waitFor(() =>
      expect(
        out().some((m) => m.method === "session/event" && m.params?.event?.kind === "ready"),
      ).toBe(true),
    );
  }
  return { call, lines, options: q.options };
};

const recorder = (answer: (uuid: string, o: Dict) => Promise<unknown>) => {
  const calls: [string, Dict][] = [];
  const rewindFiles = async (uuid: string, o: Dict) => {
    calls.push([uuid, o]);
    return answer(uuid, o);
  };
  return { calls, rewindFiles };
};

const rewind = (call: (m: string, p: Dict) => Promise<Msg>, uuid: string, dryRun: unknown) =>
  call("session/rewindFiles", { sessionKey: "k1", uuid, dryRun });

const fork = (call: (m: string, p: Dict) => Promise<Msg>, uuid: string) =>
  call("session/fork", { sessionKey: "k1", uuid });

const bytes = (s: string) => Buffer.byteLength(s, "utf8");

afterEach(() => {
  for (const end of ends.splice(0)) end();
});

test("checkpoints_are_on", async () => {
  const { options } = await open({}, fakeSessions([]).fns, null);
  expect(options().enableFileCheckpointing).toBe(true);
});

test("dry_run_is_passed_and_mapped", async () => {
  const r = recorder(async () => fixture("rewind/dry-run.json"));
  const { call } = await open({ rewindFiles: r.rewindFiles });
  const reply = await rewind(call, MSG, true);
  expect(reply.error).toBeUndefined();
  expect(r.calls).toEqual([[MSG, { dryRun: true }]]);
  expect(reply.result).toEqual({
    canRewind: true,
    error: null,
    filesChanged: ["/tmp/peroun-fixture/repo/alpha.txt", "/tmp/peroun-fixture/repo/notes/beta.md"],
    filesTotal: 2,
    insertions: 1,
    deletions: 2,
    skipped: 0,
  });

  const paths = ["/tmp/peroun-fixture/repo/alpha.txt", "/tmp/peroun-fixture/repo/notes/beta.md"];
  const none = {
    canRewind: true,
    error: null,
    filesChanged: [],
    filesTotal: 0,
    insertions: 0,
    deletions: 0,
  };
  expect(toRewindResult(fixture("rewind/dry-run-first-message.json"), true)).toEqual({
    canRewind: true,
    error: null,
    filesChanged: paths,
    filesTotal: 2,
    insertions: 0,
    deletions: 2,
    skipped: 0,
  });
  expect(toRewindResult(fixture("rewind/dry-run-nothing-to-change.json"), true)).toEqual({
    ...none,
    skipped: 0,
  });
  expect(toRewindResult(fixture("rewind/real-run.json"), false)).toEqual({ ...none, skipped: 0 });
  expect(toRewindResult(fixture("rewind/refused-no-checkpoint.json"), true)).toEqual({
    ...none,
    canRewind: false,
    error: "No file checkpoint found for this message.",
    skipped: 0,
  });

  const withBackup = { ...(fixture("rewind/dry-run.json") as Dict), skippedForFailedBackup: 3 };
  expect(toRewindResult(withBackup, true).skipped).toBe(3);
  expect(toRewindResult({ canRewind: true, skippedLinks: 5 }, true).skipped).toBe(0);
});

test("real_run_counts_skipped_links", async () => {
  const r = recorder(async () => ({ canRewind: true, skippedLinks: 2 }));
  const { call } = await open({ rewindFiles: r.rewindFiles });
  const reply = await rewind(call, MSG, false);
  expect(reply.error).toBeUndefined();
  expect(r.calls).toEqual([[MSG, { dryRun: false }]]);
  expect(reply.result).toEqual({
    canRewind: true,
    error: null,
    filesChanged: [],
    filesTotal: 0,
    insertions: 0,
    deletions: 0,
    skipped: 2,
  });
  expect(toRewindResult({ canRewind: true, skippedForFailedBackup: 4 }, false).skipped).toBe(0);
});

test("rewind_text_is_cleaned_and_bounded", async () => {
  const error = `\u001b[31mNo checkpoint\u001b[0m ${"e".repeat(2_000)}`;
  const paths = Array.from({ length: 250 }, (_, i) => `/tmp/peroun-fixture/repo/f${i}.txt`);
  paths[3] = "/tmp/peroun-fixture/repo/\u202eevil.txt";
  paths[5] = "";
  const r = recorder(async () => ({
    canRewind: false,
    error,
    filesChanged: paths,
    insertions: 7,
    deletions: 9,
  }));
  const { call } = await open({ rewindFiles: r.rewindFiles });
  const reply = await rewind(call, MSG, true);
  expect(reply.error).toBeUndefined();
  const got = reply.result as {
    canRewind: boolean;
    error: string;
    filesChanged: string[];
    insertions: number;
    deletions: number;
  };
  expect(got.canRewind).toBe(false);
  expect(got.error).toBe(cleanLine(error, 300));
  expect(got.error).not.toContain("\u001b");
  expect(got.error).not.toContain("[31m");
  expect(got.error.startsWith("No checkpoint e")).toBe(true);
  expect(bytes(got.error)).toBeLessThanOrEqual(303);
  expect(bytes(got.error)).toBeGreaterThan(250);

  expect(MAX_REWIND_FILES).toBe(200);
  expect(got.filesChanged).toHaveLength(200);
  expect(got.filesChanged).not.toContain("");
  expect(got.filesChanged.join("\n")).not.toContain("\u202e");
  const kept = paths.filter((p) => p !== "" && !p.includes("\u202e"));
  expect(got.filesChanged).toEqual(kept.slice(0, 200));
  expect(got.filesTotal).toBe(249);
  expect(got.insertions).toBe(7);
  expect(got.deletions).toBe(9);

  const long = `/tmp/peroun-fixture/${"d".repeat(2_000)}`;
  const spaced = "/tmp/peroun-fixture/a  b.txt";
  const one = toRewindResult({ canRewind: true, filesChanged: [long, spaced, "x\ny"] }, true);
  expect(one.filesChanged).toEqual([spaced]);
  expect(one.filesTotal).toBe(3);
  expect(toRewindResult({ canRewind: true, insertions: "3", deletions: -1 }, true)).toMatchObject({
    insertions: 0,
  });
});

test("rewind_params_are_checked", async () => {
  const r = recorder(async () => fixture("rewind/dry-run.json"));
  const { call } = await open({ rewindFiles: r.rewindFiles });
  const bad: Dict[] = [
    { sessionKey: "k1", uuid: "ABC", dryRun: true },
    { sessionKey: "k1", uuid: MSG.toUpperCase(), dryRun: true },
    { sessionKey: "k1", uuid: "cccccccc-0000-1000-8000-000000000001", dryRun: true },
    { sessionKey: "k1", uuid: 42, dryRun: true },
    { sessionKey: "k1", dryRun: true },
    { sessionKey: "k1", uuid: MSG },
    { sessionKey: "k1", uuid: MSG, dryRun: "true" },
    { sessionKey: "k1", uuid: MSG, dryRun: 1 },
  ];
  for (const params of bad) {
    const reply = await call("session/rewindFiles", params);
    expect(reply.result).toBeUndefined();
    expect(reply.error?.code).toBe(-32602);
  }
  expect(r.calls).toEqual([]);
});

test("rewind_errors_hide_sdk_text", async () => {
  const thrown = (fixture("rewind/thrown-no-checkpoint.json") as { thrown: string }).thrown;
  const errors = [new Error("token fake-token-1234"), new Error(thrown)];
  let i = 0;
  const r = recorder(async () => {
    throw errors[i++];
  });
  const { call, lines } = await open({ rewindFiles: r.rewindFiles });
  for (const dryRun of [true, false]) {
    const reply = await rewind(call, MSG, dryRun);
    expect(reply.result).toBeUndefined();
    expect(reply.error?.code).toBe(-32000);
    expect(reply.error?.message).toBe("Could not rewind files");
  }
  expect(r.calls).toHaveLength(2);
  expect(lines.join("\n")).not.toContain("fake-token");
  expect(lines.join("\n")).not.toContain(thrown);

  const without = await open({});
  const reply = await rewind(without.call, MSG, true);
  expect(reply.result).toBeUndefined();
  expect(reply.error?.code).toBe(-32601);
  expect(reply.error?.message).toBe("this agent cannot rewind files");
});

test("fork_before_the_message", async () => {
  const s = fakeSessions(fourEntries);
  const { call } = await open({}, s.fns);
  const reply = await fork(call, U2);
  expect(reply.error).toBeUndefined();
  expect(reply.result).toEqual({ agentSessionId: FORK_ID });
  expect(s.reads).toEqual([[AGENT_ID, { dir: "/tmp/work" }]]);
  expect(s.forks).toEqual([[AGENT_ID, { dir: "/tmp/work", upToMessageId: A1 }]]);
});

test("fork_of_the_first_message_is_empty", async () => {
  const s = fakeSessions(fourEntries);
  const { call } = await open({}, s.fns);
  const reply = await fork(call, U1);
  expect(reply.error).toBeUndefined();
  expect(reply.result).toEqual({ agentSessionId: null });
  expect(s.reads).toHaveLength(1);
  expect(s.forks).toEqual([]);
});

test("fork_needs_a_known_message", async () => {
  const s = fakeSessions(fixture("messages/session-messages.json"));
  const { call } = await open({}, s.fns);
  const ids = [
    "99999999-9999-4999-8999-999999999999",
    "e0000000-0000-4000-8000-000000000001",
    "e0000000-0000-4000-8000-000000000002",
  ];
  for (const id of ids) {
    const reply = await fork(call, id);
    expect(reply.result).toBeUndefined();
    expect(reply.error?.code).toBe(-32000);
    expect(reply.error?.message).toBe("This message is not in the saved conversation yet");
  }
  expect(s.forks).toEqual([]);

  const known = await fork(call, "22222222-2222-4222-8222-222222222222");
  expect(known.result).toEqual({ agentSessionId: FORK_ID });
  expect(s.forks).toEqual([
    [AGENT_ID, { dir: "/tmp/work", upToMessageId: "e0000000-0000-4000-8000-000000000003" }],
  ]);
});

test("fork_before_ready_is_refused", async () => {
  const s = fakeSessions(fourEntries);
  const { call } = await open({}, s.fns, null);
  const reply = await fork(call, U2);
  expect(reply.result).toBeUndefined();
  expect(reply.error?.code).toBe(-32000);
  expect(reply.error?.message).toBe("The session has not started yet");
  expect(s.reads).toEqual([]);
  expect(s.forks).toEqual([]);
});

test("fork_errors_hide_sdk_text", async () => {
  const answers: (() => Promise<{ sessionId: string }>)[] = [
    async () => {
      throw new Error("token fake-token-1234");
    },
    async () => ({ sessionId: "../x" }),
    async () => ({ sessionId: "F0000000-0000-4000-8000-0000000000F1" }),
  ];
  let i = 0;
  const s = fakeSessions(fourEntries, () =>
    (answers[i++] as () => Promise<{ sessionId: string }>)(),
  );
  const { call, lines } = await open({}, s.fns);
  for (const _ of answers) {
    const reply = await fork(call, U2);
    expect(reply.result).toBeUndefined();
    expect(reply.error?.code).toBe(-32000);
    expect(reply.error?.message).toBe("Could not fork the session");
  }
  expect(s.forks).toHaveLength(3);
  expect(lines.join("\n")).not.toContain("fake-token");
  expect(lines.join("\n")).not.toContain("../x");
});

test("fork_point_helper", () => {
  expect(forkPoint(fourEntries, U1)).toEqual({ found: true, upTo: null });
  expect(forkPoint(fourEntries, U2)).toEqual({ found: true, upTo: A1 });
  expect(forkPoint(fourEntries, A1)).toEqual({ found: false });
  expect(forkPoint(fourEntries, MSG)).toEqual({ found: false });
  expect(forkPoint([], U1)).toEqual({ found: false });

  const saved = fixture("messages/session-messages.json") as SessionEntry[];
  expect(forkPoint(saved, "11111111-1111-4111-8111-111111111111")).toEqual({
    found: true,
    upTo: null,
  });
  expect(forkPoint(saved, "22222222-2222-4222-8222-222222222222")).toEqual({
    found: true,
    upTo: "e0000000-0000-4000-8000-000000000003",
  });
  expect(forkPoint(saved, "33333333-3333-4333-8333-333333333333")).toEqual({
    found: true,
    upTo: "e0000000-0000-4000-8000-000000000008",
  });
  for (const id of [
    "e0000000-0000-4000-8000-000000000001",
    "e0000000-0000-4000-8000-000000000002",
    "e0000000-0000-4000-8000-000000000007",
    "99999999-9999-4999-8999-999999999999",
  ]) {
    expect(forkPoint(saved, id)).toEqual({ found: false });
  }
});
