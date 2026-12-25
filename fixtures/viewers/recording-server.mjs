// Answers 204 to every request on 127.0.0.1 and appends each request line to a log, so any
// request a hostile fixture manages to make is evidence.
// Usage: node recording-server.mjs [port] [log path]
import { appendFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import process from "node:process";

const port = Number(process.argv[2] ?? process.env.RECORDING_PORT ?? 47801);
const log = process.argv[3] ?? process.env.RECORDING_LOG ?? "recording.log";

writeFileSync(log, "");
const server = createServer((req, res) => {
  appendFileSync(
    log,
    `${new Date().toISOString()} ${req.method} ${req.url} HTTP/${req.httpVersion}\n`,
  );
  req.resume();
  res.writeHead(204, { "Cache-Control": "no-store" });
  res.end();
});
server.listen(port, "127.0.0.1", () => {
  process.stdout.write(`recording on http://127.0.0.1:${port} into ${log}\n`);
});
