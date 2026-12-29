#!/usr/bin/env node
// A scripted stand-in for the model API's messages endpoint, so the agent CLI runs without a model.
// Each request's reply follows directive lines in the last prompt (a user turn without
// tool_result blocks); the number of assistant turns after that prompt picks the step:
//   %%text|<words>                  final text (default "ok")
//   %%slow|<ms>                     delay the first reply to this prompt
//   %%write|<abs path>|<content>    Write tool call (\n in content becomes a newline)
//   %%edit|<abs path>|<old>|<new>   Edit tool call
//   %%read|<abs path>               Read tool call
//   %%bash|<command>|<0 or 1>       Bash tool call, 1 sets run_in_background
//   %%agent|<type>|<prompt>         subagent call (the tool the request offers: Agent or Task)
//   %%fgagent|<type>|<prompt>       the same with run_in_background false
//   %%error|<message>               an error event instead of a reply
// A request offering no tools (titles, summaries) gets plain text. Every request is appended to
// the JSON lines file FAKE_MODEL_LOG with image data replaced by its length and SHA-256.
// FAKE_MODEL_HEADERS names a JSON file holding one header set ({ http, headers, body? }), read
// per request: its headers go on every /v1/messages answer, and http 429 answers 429 with body.
// Usage: node fake-model-service.mjs <port> (0 picks a free port, printed on stdout).
import { createHash } from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import { fileURLToPath } from "node:url";

const isPrompt = (m) =>
  m?.role === "user" &&
  !(Array.isArray(m.content) && m.content.some((b) => b?.type === "tool_result"));

const textOf = (content) =>
  typeof content === "string"
    ? content
    : (Array.isArray(content) ? content : [])
        .filter((b) => b?.type === "text")
        .map((b) => b.text)
        .join("\n");

export function plan(body) {
  const messages = Array.isArray(body?.messages) ? body.messages : [];
  let at = -1;
  for (let i = messages.length - 1; i >= 0; i--) {
    if (isPrompt(messages[i])) {
      at = i;
      break;
    }
  }
  const prompt = at < 0 ? "" : textOf(messages[at].content);
  const steps = prompt
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.startsWith("%%"))
    .map((l) => l.slice(2).split("|"));
  const step = messages.slice(at + 1).filter((m) => m?.role === "assistant").length;
  const slow = steps.find((s) => s[0] === "slow");
  const actions = steps.filter((s) => s[0] !== "slow");
  const tools = (Array.isArray(body?.tools) ? body.tools : []).map((t) => t?.name);
  return { actions, step, delayMs: step === 0 && slow ? Number(slow[1]) || 0 : 0, tools };
}

let toolCounter = 0;
const toolId = () => `toolu_probe_${String(++toolCounter).padStart(4, "0")}`;

export function reply({ actions, step, tools }) {
  if (tools.length === 0) return { blocks: [{ type: "text", text: "Probe title" }] };
  const tool = actions.filter((a) => a[0] !== "text" && a[0] !== "error")[step];
  const err = actions.find((a) => a[0] === "error");
  if (err && step === 0) return { error: err[1] ?? "scripted error" };
  if (!tool) {
    const text = actions.find((a) => a[0] === "text");
    return { blocks: [{ type: "text", text: text ? text.slice(1).join("|") : "ok" }] };
  }
  const [kind, ...args] = tool;
  const call = (name, input) => ({ blocks: [{ type: "tool_use", id: toolId(), name, input }] });
  if (kind === "write") return call("Write", { file_path: args[0], content: newlines(args[1]) });
  if (kind === "edit") {
    return call("Edit", { file_path: args[0], old_string: args[1], new_string: args[2] });
  }
  if (kind === "read") return call("Read", { file_path: args[0] });
  if (kind === "bash") {
    const input = { command: args[0], description: `Run ${args[0]}` };
    if (args[1] === "1") input.run_in_background = true;
    return call("Bash", input);
  }
  if (kind === "agent" || kind === "fgagent") {
    const input = {
      description: "Probe subagent",
      prompt: args.slice(1).join("|"),
      subagent_type: args[0],
    };
    if (kind === "fgagent") input.run_in_background = false;
    return call(tools.includes("Agent") ? "Agent" : "Task", input);
  }
  return { blocks: [{ type: "text", text: `unknown directive ${kind}` }] };
}

const newlines = (s = "") => s.replace(/\\n/g, "\n");

// Width and height from a PNG, GIF, WebP or JPEG header; null for anything else.
export function dims(b) {
  if (b.length > 24 && b.readUInt32BE(0) === 0x89504e47)
    return [b.readUInt32BE(16), b.readUInt32BE(20)];
  if (b.length > 10 && b.toString("latin1", 0, 3) === "GIF")
    return [b.readUInt16LE(6), b.readUInt16LE(8)];
  if (b.length > 30 && b.toString("latin1", 8, 12) === "WEBP") {
    const kind = b.toString("latin1", 12, 16);
    if (kind === "VP8L") {
      const v = b.readUInt32LE(21);
      return [(v & 0x3fff) + 1, ((v >> 14) & 0x3fff) + 1];
    }
    if (kind === "VP8X") return [b.readUIntLE(24, 3) + 1, b.readUIntLE(27, 3) + 1];
    return [b.readUInt16LE(26) & 0x3fff, b.readUInt16LE(28) & 0x3fff];
  }
  for (let i = 2; b[0] === 0xff && b[1] === 0xd8 && i + 9 < b.length; ) {
    const marker = b[i + 1];
    if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) {
      return [b.readUInt16BE(i + 7), b.readUInt16BE(i + 5)];
    }
    i += 2 + b.readUInt16BE(i + 2);
  }
  return null;
}

const redact = (body) =>
  JSON.parse(JSON.stringify(body ?? null), (k, v) => {
    if (k !== "data" || typeof v !== "string") return v;
    const size = dims(Buffer.from(v, "base64"));
    return {
      length: v.length,
      sha256: createHash("sha256").update(v).digest("hex"),
      width: size?.[0] ?? null,
      height: size?.[1] ?? null,
    };
  });

const sse = (res, event, data) => res.write(`event: ${event}\ndata: ${JSON.stringify(data)}\n\n`);

function stream(res, model, out, extra = {}) {
  res.writeHead(200, {
    "Content-Type": "text/event-stream",
    "Cache-Control": "no-cache",
    ...extra,
  });
  const id = `msg_probe_${Date.now().toString(36)}`;
  const usage = { input_tokens: 10, output_tokens: 1 };
  sse(res, "message_start", {
    type: "message_start",
    message: {
      id,
      type: "message",
      role: "assistant",
      model,
      content: [],
      stop_reason: null,
      stop_sequence: null,
      usage,
    },
  });
  if (out.error) {
    sse(res, "error", {
      type: "error",
      error: { type: "invalid_request_error", message: out.error },
    });
    return res.end();
  }
  out.blocks.forEach((b, index) => {
    const start = b.type === "text" ? { type: "text", text: "" } : { ...b, input: {} };
    sse(res, "content_block_start", { type: "content_block_start", index, content_block: start });
    const delta =
      b.type === "text"
        ? { type: "text_delta", text: b.text }
        : { type: "input_json_delta", partial_json: JSON.stringify(b.input) };
    sse(res, "content_block_delta", { type: "content_block_delta", index, delta });
    sse(res, "content_block_stop", { type: "content_block_stop", index });
  });
  const stop = out.blocks.some((b) => b.type === "tool_use") ? "tool_use" : "end_turn";
  sse(res, "message_delta", {
    type: "message_delta",
    delta: { stop_reason: stop, stop_sequence: null },
    usage: { output_tokens: 5 },
  });
  sse(res, "message_stop", { type: "message_stop" });
  res.end();
}

function whole(res, model, out, extra = {}) {
  if (out.error) {
    res.writeHead(400, { "Content-Type": "application/json", ...extra });
    return res.end(
      JSON.stringify({
        type: "error",
        error: { type: "invalid_request_error", message: out.error },
      }),
    );
  }
  const stop = out.blocks.some((b) => b.type === "tool_use") ? "tool_use" : "end_turn";
  res.writeHead(200, { "Content-Type": "application/json", ...extra });
  res.end(
    JSON.stringify({
      id: `msg_probe_${Date.now().toString(36)}`,
      type: "message",
      role: "assistant",
      model,
      content: out.blocks,
      stop_reason: stop,
      stop_sequence: null,
      usage: { input_tokens: 10, output_tokens: 5 },
    }),
  );
}

const headerSet = (file) => {
  if (!file) return null;
  const set = JSON.parse(fs.readFileSync(file, "utf8"));
  return { http: set?.http ?? 200, headers: set?.headers ?? {}, body: set?.body };
};

export function startFakeModel({
  port = 0,
  logFile = process.env.FAKE_MODEL_LOG,
  headersFile = process.env.FAKE_MODEL_HEADERS,
} = {}) {
  const server = http.createServer((req, res) => {
    const chunks = [];
    req.on("data", (c) => chunks.push(c));
    req.on("end", () => {
      let body = null;
      try {
        body = chunks.length ? JSON.parse(Buffer.concat(chunks).toString("utf8")) : null;
      } catch {
        body = { unparsed: true };
      }
      const path = (req.url ?? "").split("?")[0];
      if (logFile) {
        const entry = {
          at: Date.now(),
          method: req.method,
          path,
          headers: Object.keys(req.headers),
          body: redact(body),
        };
        fs.appendFileSync(logFile, `${JSON.stringify(entry)}\n`);
      }
      if (req.method === "POST" && path === "/v1/messages/count_tokens") {
        res.writeHead(200, { "Content-Type": "application/json" });
        return res.end(JSON.stringify({ input_tokens: 10 }));
      }
      if (req.method !== "POST" || path !== "/v1/messages") {
        res.writeHead(404, { "Content-Type": "application/json" });
        return res.end(
          JSON.stringify({
            type: "error",
            error: { type: "not_found_error", message: "not found" },
          }),
        );
      }
      const set = headerSet(headersFile);
      if (set?.http === 429) {
        res.writeHead(429, { "Content-Type": "application/json", ...set.headers });
        return res.end(JSON.stringify(set.body ?? {}));
      }
      const p = plan(body);
      const out = reply(p);
      const model = typeof body?.model === "string" ? body.model : "probe-model";
      const extra = set?.headers ?? {};
      setTimeout(() => (body?.stream ? stream : whole)(res, model, out, extra), p.delayMs);
    });
  });
  return new Promise((resolve) => {
    server.listen(port, "127.0.0.1", () => resolve({ server, port: server.address().port }));
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { port } = await startFakeModel({ port: Number(process.argv[2] ?? 0) });
  console.log(port);
}
