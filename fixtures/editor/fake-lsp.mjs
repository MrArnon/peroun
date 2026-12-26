// A scripted language server for tests: node fake-lsp.mjs <scenario.json>. No dependencies.
// The scenario's keys are described in README.md beside this file.
import { spawn } from "node:child_process";
import { appendFileSync, readFileSync } from "node:fs";

const scenario = process.argv[2] ? JSON.parse(readFileSync(process.argv[2], "utf8")) : {};
const DEFAULT_CAPABILITIES = {
  textDocumentSync: { openClose: true, change: 2, save: { includeText: false } },
  hoverProvider: true,
  definitionProvider: true,
  completionProvider: { triggerCharacters: ["."], resolveProvider: true },
};

const log = (entry) => {
  if (scenario.log) appendFileSync(scenario.log, `${JSON.stringify(entry)}\n`);
};

const frame = (message) => {
  const body = Buffer.from(JSON.stringify({ jsonrpc: "2.0", ...message }), "utf8");
  return Buffer.concat([Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, "ascii"), body]);
};
const send = (message) => process.stdout.write(frame(message));

let nextId = 1;
const sendAll = (messages, uri) => {
  for (const m of messages ?? []) {
    const text = JSON.stringify(m).replaceAll('"$uri"', JSON.stringify(uri ?? null));
    const message = JSON.parse(text);
    if (
      message.method &&
      !message.method.startsWith("$/") &&
      message.id === undefined &&
      message.request
    ) {
      message.id = `fake-${nextId++}`;
    }
    delete message.request;
    send(message);
  }
};

const DEFAULT_RESULTS = {
  initialize: () => ({
    capabilities: scenario.capabilities ?? DEFAULT_CAPABILITIES,
    serverInfo: { name: "fake-lsp" },
  }),
  "textDocument/completion": () => ({ isIncomplete: false, items: [] }),
};

const answer = (message) => {
  const replies = scenario.replies ?? {};
  const result =
    message.method in replies
      ? replies[message.method]
      : (DEFAULT_RESULTS[message.method]?.() ?? null);
  const delay = scenario.delayMs?.[message.method] ?? 0;
  const reply = () => send({ id: message.id, result });
  if (delay > 0) setTimeout(reply, delay);
  else reply();
};

let shutDown = false;
const handle = (message) => {
  log({ received: message });
  const { method } = message;
  if (method === undefined) return;
  if (method === "shutdown") {
    if (scenario.ignoreShutdown) return;
    shutDown = true;
    send({ id: message.id, result: null });
  } else if (method === "exit") {
    if (!scenario.ignoreShutdown) process.exit(shutDown ? 0 : 1);
  } else if (method === "initialized") {
    sendAll(scenario.requests?.map((r) => ({ request: true, ...r })));
    // Written 10 ms apart, so each part reaches the client as its own read.
    for (const [n, raw] of (scenario.raw ?? []).entries()) {
      setTimeout(() => process.stdout.write(Buffer.from(raw, "latin1")), 10 * n);
    }
    if (scenario.noRead) {
      process.stdin.pause();
      process.stdin.removeAllListeners("data");
      // A paused input keeps no handle alive, so without this node would exit instead.
      setInterval(() => {}, 60_000);
    }
  } else if (method === "textDocument/didOpen") {
    sendAll(scenario.onOpen, message.params?.textDocument?.uri);
  } else if (message.id !== undefined) {
    answer(message);
  }
  if (method === scenario.exitOn) setTimeout(() => process.exit(3), 20);
};

let buffer = Buffer.alloc(0);
const read = (chunk) => {
  buffer = Buffer.concat([buffer, chunk]);
  for (;;) {
    const end = buffer.indexOf("\r\n\r\n");
    if (end < 0) return;
    const header = buffer.subarray(0, end).toString("ascii");
    const length = Number(/content-length:\s*(\d+)/i.exec(header)?.[1]);
    if (!Number.isFinite(length)) process.exit(4);
    if (buffer.length < end + 4 + length) return;
    const body = buffer.subarray(end + 4, end + 4 + length).toString("utf8");
    buffer = buffer.subarray(end + 4 + length);
    handle(JSON.parse(body));
  }
};

if (scenario.stderr > 0) process.stderr.write("e".repeat(scenario.stderr));
if (scenario.child) {
  const child = spawn(process.execPath, ["-e", "setTimeout(() => {}, 600000)"], {
    stdio: "ignore",
  });
  log({ child: child.pid });
}
process.stdin.on("data", read);
process.stdin.on("end", () => {
  if (!scenario.ignoreShutdown) process.exit(0);
});
