import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Token } from "../../src/viewer/tokens/tokenize";

type Request = { id: unknown; text: string; language: string };

class FakeWorker extends EventTarget {
  static made: FakeWorker[] = [];
  posted: Request[] = [];
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  constructor(
    readonly url: URL | string,
    readonly options?: WorkerOptions,
  ) {
    super();
    FakeWorker.made.push(this);
  }
  postMessage(message: Request) {
    this.posted.push(message);
  }
  terminate() {}
  reply(data: unknown) {
    const event = new MessageEvent("message", { data });
    this.onmessage?.(event);
    this.dispatchEvent(event);
  }
  fail() {
    const event = new Event("error");
    this.onerror?.(event);
    this.dispatchEvent(event);
  }
}

const plain = (...lines: string[]): Token[][] => lines.map((text) => [{ text, type: null }]);

async function load() {
  return (await import("../../src/viewer/tokens/tokenize")).tokenize;
}

beforeEach(() => {
  vi.resetModules();
  FakeWorker.made = [];
  vi.stubGlobal("Worker", FakeWorker);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

test("worker_message_shape", async () => {
  const tokenize = await load();

  expect(await tokenize("a\nb", null)).toEqual(plain("a", "b"));
  expect(await tokenize("a", "not-a-grammar")).toEqual(plain("a"));
  expect(FakeWorker.made).toHaveLength(0);

  const first = tokenize("x", "rust");
  await vi.waitFor(() => expect(FakeWorker.made).toHaveLength(1));
  const worker = FakeWorker.made[0];
  expect(String(worker.url)).toMatch(/codeTokens/);
  expect(worker.options).toEqual({ type: "module" });
  await vi.waitFor(() => expect(worker.posted).toHaveLength(1));
  const firstId = worker.posted[0].id;
  expect(worker.posted[0]).toEqual({ id: firstId, text: "x", language: "rust" });

  const second = tokenize("y", "rust");
  await vi.waitFor(() => expect(worker.posted).toHaveLength(2));
  const secondId = worker.posted[1].id;
  expect(secondId).not.toEqual(firstId);
  expect(FakeWorker.made).toHaveLength(1);

  const secondLines: Token[][] = [[{ text: "y", type: "keyword" }]];
  const firstLines: Token[][] = [[{ text: "x", type: "function" }]];
  worker.reply({ id: secondId, lines: secondLines });
  worker.reply({ id: firstId, lines: firstLines });
  expect(await first).toEqual(firstLines);
  expect(await second).toEqual(secondLines);

  const unknown = tokenize("p\nq", "rust");
  await vi.waitFor(() => expect(worker.posted).toHaveLength(3));
  worker.reply({ id: worker.posted[2].id, lines: null });
  expect(await unknown).toEqual(plain("p", "q"));
  expect(FakeWorker.made).toHaveLength(1);

  const failing = tokenize("m\nn", "python");
  await vi.waitFor(() => expect(worker.posted).toHaveLength(4));
  expect(worker.posted[3]).toEqual({ id: worker.posted[3].id, text: "m\nn", language: "python" });
  worker.fail();
  expect(await failing).toEqual(plain("m", "n"));
});
