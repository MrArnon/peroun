// A scripted protocol agent for the account requests: node fake-account-agent.mjs <scenario.json>.
// Keys: initialize (its answer), answers (method -> result), errors (method -> JSON-RPC error),
// delayMs (method -> ms before the answer), ignoreEof, log (one {"received": …} line a message).
// Methods without an answer answer -32601.
import { appendFileSync, readFileSync } from "node:fs";

const scenario = JSON.parse(readFileSync(process.argv[2], "utf8"));
const log = (entry) => {
  if (scenario.log) appendFileSync(scenario.log, `${JSON.stringify(entry)}\n`);
};
const send = (message) =>
  process.stdout.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`);

const answerOf = (method) => {
  if (method === "initialize") return scenario.initialize;
  return scenario.answers?.[method];
};

const handle = (message) => {
  log({ received: message });
  if (message.id === undefined || message.method === undefined) return;
  const error = scenario.errors?.[message.method];
  const result = answerOf(message.method);
  const out = () => {
    if (error) send({ id: message.id, error });
    else if (result === undefined)
      send({ id: message.id, error: { code: -32601, message: "Method not found" } });
    else send({ id: message.id, result });
  };
  const delay = scenario.delayMs?.[message.method] ?? 0;
  if (delay > 0) setTimeout(out, delay);
  else out();
};

let partial = "";
process.stdin.setEncoding("utf8");
process.stdin.on("data", (chunk) => {
  partial += chunk;
  for (;;) {
    const end = partial.indexOf("\n");
    if (end < 0) return;
    const line = partial.slice(0, end).replace(/\r$/, "");
    partial = partial.slice(end + 1);
    if (line.trim() !== "") handle(JSON.parse(line));
  }
});
process.stdin.on("end", () => {
  if (scenario.ignoreEof) setInterval(() => {}, 60_000);
  else process.exit(0);
});
