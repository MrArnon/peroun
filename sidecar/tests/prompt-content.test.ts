import { afterEach, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { userContent } from "../src/claude/content.js";
import { createMockBackend } from "../src/mock-backend.js";
import type { PromptImage } from "../src/protocol.js";
import { createServer } from "../src/server.js";

type Dict = Record<string, unknown>;
type Msg = { id?: number; result?: unknown; error?: { code: number; message: string } };
type Pushed = {
  type: string;
  message: { role: string; content: unknown };
  parent_tool_use_id: unknown;
  origin: { kind: string };
  uuid?: string;
};

const ends: (() => void)[] = [];

const fakeQuery = () => {
  const pushed: Pushed[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let done = false;
  ends.push(() => {
    done = true;
    const w = waiter;
    waiter = undefined;
    w?.({ value: undefined, done: true });
  });
  const queryFn = ({ prompt }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    void (async () => {
      for await (const m of prompt) pushed.push(m as Pushed);
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]() {
        return {
          next: () =>
            new Promise<IteratorResult<unknown>>((resolve) => {
              if (done) resolve({ value: undefined, done: true });
              else waiter = resolve;
            }),
          return: async () => ({ value: undefined, done: true as const }),
        };
      },
      interrupt: async () => {},
      setPermissionMode: async () => {},
      close: () => {},
    };
  };
  return { queryFn, pushed };
};

const open = async (backend: Parameters<typeof createServer>[0]) => {
  const lines: string[] = [];
  const server = createServer(backend, (l) => lines.push(l));
  let next = 1;
  const call = async (method: string, params: Dict): Promise<Msg> => {
    const id = next++;
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    return vi.waitFor(() => {
      const found = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
      if (!found) throw new Error(`no reply for ${id}`);
      return found;
    });
  };
  const started = await call("session/start", {
    sessionKey: "k1",
    cwd: "/tmp/work",
    claudePath: "/opt/fake-agent/bin/agent",
  });
  expect(started.error).toBeUndefined();
  const prompt = (extra: Dict) =>
    call("session/prompt", { sessionKey: "k1", text: "hi", ...extra });
  return { call, prompt };
};

const openClaude = async () => {
  const fake = fakeQuery();
  const backend = createClaudeBackend(fake.queryFn as never, async () => "2.1.400");
  return { ...(await open(backend)), pushed: fake.pushed };
};

const PNG = "ZmFrZS1wbmc=";
const JPEG = "ZmFrZS1qcGVn";
const png: PromptImage = { mediaType: "image/png", data: PNG };
const jpeg: PromptImage = { mediaType: "image/jpeg", data: JPEG };
const pngBlock = { type: "image", source: { type: "base64", media_type: "image/png", data: PNG } };
const jpegBlock = {
  type: "image",
  source: { type: "base64", media_type: "image/jpeg", data: JPEG },
};
const ID = "00000000-0000-4000-8000-000000000001";

const settle = () => new Promise((r) => setTimeout(r, 20));

afterEach(() => {
  for (const end of ends.splice(0)) end();
  vi.restoreAllMocks();
});

test("text_only_prompt_keeps_its_shape", async () => {
  const { prompt, pushed } = await openClaude();
  const reply = await prompt({});
  expect(reply.error).toBeUndefined();
  expect(reply.result).toEqual({});
  await vi.waitFor(() => expect(pushed).toHaveLength(1));
  const m = pushed[0];
  expect(m).toMatchObject({
    type: "user",
    message: { role: "user", content: "hi" },
    parent_tool_use_id: null,
    origin: { kind: "human" },
  });
  expect(m?.message).toEqual({ role: "user", content: "hi" });
  expect(m).not.toHaveProperty("uuid");
  await settle();
  expect(pushed).toHaveLength(1);
});

test("uuid_is_passed_on", async () => {
  const { prompt, pushed } = await openClaude();
  const reply = await prompt({ uuid: ID });
  expect(reply.error).toBeUndefined();
  expect(reply.result).toEqual({});
  await vi.waitFor(() => expect(pushed).toHaveLength(1));
  expect(pushed[0]?.uuid).toBe(ID);
  expect(pushed[0]?.message).toEqual({ role: "user", content: "hi" });
  expect(pushed[0]?.origin).toEqual({ kind: "human" });
});

test("bad_uuid_is_refused", async () => {
  const { prompt, pushed } = await openClaude();
  const bad: unknown[] = [
    "ABC",
    "AAAAAAAA-AAAA-4AAA-8AAA-AAAAAAAAAAAA",
    "aaaaaaaa-aaaa-1aaa-8aaa-aaaaaaaaaaaa",
    42,
  ];
  for (const uuid of bad) {
    const reply = await prompt({ uuid });
    expect(reply.result).toBeUndefined();
    expect(reply.error?.code).toBe(-32602);
    expect(reply.error?.message).toBe("uuid is not a message id");
  }
  await settle();
  expect(pushed).toEqual([]);

  await prompt({ text: "after" });
  await vi.waitFor(() => expect(pushed).toHaveLength(1));
  expect(pushed[0]?.message.content).toBe("after");
});

test("images_become_blocks_before_text", async () => {
  const { prompt, pushed } = await openClaude();
  const reply = await prompt({ text: "look", uuid: ID, images: [png, jpeg] });
  expect(reply.error).toBeUndefined();
  expect(reply.result).toEqual({});
  await vi.waitFor(() => expect(pushed).toHaveLength(1));
  const m = pushed[0];
  expect(m).toMatchObject({
    type: "user",
    parent_tool_use_id: null,
    origin: { kind: "human" },
    uuid: ID,
  });
  expect(m?.message).toEqual({
    role: "user",
    content: [pngBlock, jpegBlock, { type: "text", text: "look" }],
  });
});

test("bad_images_are_refused", async () => {
  const { prompt, pushed } = await openClaude();
  const bad: unknown[] = [
    Array.from({ length: 11 }, () => png),
    [{ mediaType: "image/svg+xml", data: PNG }],
    [{ mediaType: "image/png", data: "" }],
    [{ mediaType: "image/png", data: "AAAA AAA" }],
    [{ mediaType: "image/png", data: "A".repeat(7_000_004) }],
    "x",
  ];
  for (const images of bad) {
    const reply = await prompt({ images });
    expect(reply.result).toBeUndefined();
    expect(reply.error?.code).toBe(-32602);
    expect(reply.error?.message).toBe("images are not valid");
  }
  await settle();
  expect(pushed).toEqual([]);

  const ten = Array.from({ length: 10 }, () => png);
  expect((await prompt({ images: ten })).error).toBeUndefined();
  await vi.waitFor(() => expect(pushed).toHaveLength(1));
  expect(pushed[0]?.message.content).toEqual([
    ...Array.from({ length: 10 }, () => pngBlock),
    { type: "text", text: "hi" },
  ]);
});

test("images_over_eleven_mb_a_message_are_refused", async () => {
  const { prompt, pushed } = await openClaude();
  const big = { mediaType: "image/png", data: "A".repeat(6_000_000) };
  const reply = await prompt({ images: [big, big, big] });
  expect(reply.error?.code).toBe(-32602);
  expect(reply.error?.message).toBe("images are not valid");
  expect((await prompt({ images: [big, big] })).error).toBeUndefined();
  await vi.waitFor(() => expect(pushed).toHaveLength(1));
});

test("user_content_helper", () => {
  expect(userContent("t", [])).toBe("t");
  expect(userContent("t", [png])).toEqual([pngBlock, { type: "text", text: "t" }]);
  expect(userContent("", [png])).toEqual([pngBlock]);
});

test("mock_backend_records_extra", async () => {
  const backend = createMockBackend();
  const { prompt } = await open(backend);
  expect((await prompt({ uuid: ID, images: [png] })).error).toBeUndefined();
  expect((await prompt({ text: "plain" })).error).toBeUndefined();
  const session = backend.sessions[0];
  expect(session?.prompts).toEqual(["hi", "plain"]);
  expect(session?.extras).toHaveLength(2);
  expect(session?.extras[0]?.uuid).toBe(ID);
  expect(session?.extras[0]?.images).toEqual([png]);
  expect(session?.extras[1]).toBeUndefined();
});
