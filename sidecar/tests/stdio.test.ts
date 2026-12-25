import { EventEmitter } from "node:events";
import { expect, test } from "vitest";
import { createMockBackend } from "../src/mock-backend.js";
import { createLineDecoder, MAX_LINE_LENGTH } from "../src/protocol.js";
import { runStdio } from "../src/stdio.js";

class FakeInput extends EventEmitter {
  setEncoding() {}
}

class FakeOutput extends EventEmitter {
  lines: string[] = [];
  write(line: string, cb?: () => void) {
    if (line) this.lines.push(line);
    cb?.();
    return true;
  }
}

const setup = () => {
  const input = new FakeInput();
  const output = new FakeOutput();
  const backend = createMockBackend();
  const exits: number[] = [];
  const logs: string[] = [];
  const done = runStdio(input as never, output as never, backend, {
    exit: (c) => exits.push(c),
    log: (m) => logs.push(m),
  });
  return { input, output, backend, exits, logs, done };
};

const req = (id: number, method: string, params: unknown) =>
  `${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`;

test("end_waits_for_requests_and_closes_sessions", async () => {
  const { input, output, backend, exits, done } = setup();
  input.emit("data", req(1, "session/start", { sessionKey: "k", cwd: "/w", claudePath: "/c" }));
  input.emit("data", req(2, "initialize", {}));
  input.emit("end");
  await done;
  expect(backend.sessions[0]?.closed).toBe(true);
  const msgs = output.lines.map((l) => JSON.parse(l));
  expect(msgs.some((m) => m.id === 1 && m.result)).toBe(true);
  expect(msgs.some((m) => m.id === 2 && m.result)).toBe(true);
  expect(msgs.some((m) => m.params?.event?.kind === "closed")).toBe(true);
  expect(exits).toEqual([0]);
});

test("malformed_line_is_logged_not_fatal", async () => {
  const { input, logs, done, output } = setup();
  input.emit("data", `garbage\n${req(1, "initialize", {})}`);
  input.emit("end");
  await done;
  expect(logs).toHaveLength(1);
  expect(output.lines).toHaveLength(1);
});

test("output_errors_exit", () => {
  const { output, exits, logs } = setup();
  output.emit("error", Object.assign(new Error("x"), { code: "EPIPE" }));
  output.emit("error", Object.assign(new Error("x"), { code: "EIO" }));
  expect(exits).toEqual([0, 1]);
  expect(logs).toHaveLength(1);
});

test("write_failure_does_not_reject", async () => {
  const input = new FakeInput();
  const output = new FakeOutput();
  output.write = (line: string, cb?: () => void) => {
    if (line) throw new Error("EPIPE");
    cb?.();
    return true;
  };
  const done = runStdio(input as never, output as never, createMockBackend(), {
    exit: () => {},
    log: () => {},
  });
  input.emit("data", req(1, "initialize", {}));
  input.emit("end");
  await expect(done).resolves.toBeUndefined();
});

test("oversized_line_reported_and_skipped", () => {
  const errors: string[] = [];
  const messages: unknown[] = [];
  const feed = createLineDecoder(
    (m) => messages.push(m),
    (l) => errors.push(l),
  );
  feed("x".repeat(MAX_LINE_LENGTH + 1));
  feed(`tail\n{"a":1}\n`);
  expect(errors).toEqual(["line too long"]);
  expect(messages).toEqual([{ a: 1 }]);
});

test("oversized_request_is_answered_with_its_id", () => {
  const { input, output, logs } = setup();
  const head = `{"id":42,"jsonrpc":"2.0","method":"session/prompt","params":{"text":"`;
  input.emit("data", head);
  input.emit("data", "x".repeat(MAX_LINE_LENGTH));
  input.emit("data", `"}}\n${req(43, "initialize", {})}`);
  const msgs = output.lines.map((l) => JSON.parse(l));
  expect(msgs[0]).toEqual({
    jsonrpc: "2.0",
    id: 42,
    error: { code: -32600, message: "The message is too long to send." },
  });
  expect(logs).toHaveLength(1);
  expect(logs[0]).not.toContain("xxxx");
});

test("oversized_line_in_one_chunk_is_answered_too", () => {
  const { input, output } = setup();
  const big = `{"jsonrpc":"2.0","id":7,"method":"session/prompt","params":{"text":"${"y".repeat(MAX_LINE_LENGTH)}"}}`;
  input.emit("data", `${big}\n`);
  const msgs = output.lines.map((l) => JSON.parse(l));
  expect(msgs).toEqual([
    { jsonrpc: "2.0", id: 7, error: { code: -32600, message: "The message is too long to send." } },
  ]);
});

test("oversized_line_without_an_id_is_only_logged", () => {
  const { input, output, logs, exits } = setup();
  input.emit("data", `{"method":"x","params":"${"z".repeat(MAX_LINE_LENGTH)}"}\n`);
  input.emit("data", `[${"1,".repeat(MAX_LINE_LENGTH / 2)}1]\n`);
  expect(output.lines).toEqual([]);
  expect(logs).toHaveLength(2);
  expect(exits).toEqual([]);
});
