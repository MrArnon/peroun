import { afterEach, beforeEach, expect, test, vi } from "vitest";

class FakeWorker {
  static made: FakeWorker[] = [];
  posted: unknown[] = [];
  terminated = false;
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  constructor() {
    FakeWorker.made.push(this);
  }
  postMessage(message: unknown) {
    this.posted.push(message);
  }
  terminate() {
    this.terminated = true;
  }
}

beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers();
  FakeWorker.made = [];
  vi.stubGlobal("Worker", FakeWorker);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test("a_stuck_worker_answers_plain_and_is_replaced", async () => {
  const { tokenize, TOKENIZE_TIMEOUT_MS } = await import("../../src/viewer/tokens/tokenize");
  const first = tokenize("a\nb", "rust");
  const second = tokenize("c", "rust");
  expect(FakeWorker.made).toHaveLength(1);

  await vi.advanceTimersByTimeAsync(TOKENIZE_TIMEOUT_MS);
  expect(await first).toEqual([[{ text: "a", type: null }], [{ text: "b", type: null }]]);
  expect(await second).toEqual([[{ text: "c", type: null }]]);
  expect(FakeWorker.made[0].terminated).toBe(true);

  const third = tokenize("d", "rust");
  expect(FakeWorker.made).toHaveLength(2);
  const worker = FakeWorker.made[1];
  const { id } = worker.posted[0] as { id: number };
  const lines = [[{ text: "d", type: "keyword" }]];
  worker.onmessage?.(new MessageEvent("message", { data: { id, lines } }));
  expect(await third).toEqual(lines);
});

test("an_answer_in_time_clears_the_timer", async () => {
  const { tokenize, TOKENIZE_TIMEOUT_MS } = await import("../../src/viewer/tokens/tokenize");
  const pending = tokenize("x", "rust");
  const worker = FakeWorker.made[0];
  const { id } = worker.posted[0] as { id: number };
  worker.onmessage?.(
    new MessageEvent("message", { data: { id, lines: [[{ text: "x", type: null }]] } }),
  );
  await pending;
  await vi.advanceTimersByTimeAsync(TOKENIZE_TIMEOUT_MS);
  expect(worker.terminated).toBe(false);
});
