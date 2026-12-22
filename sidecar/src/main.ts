import { createClaudeBackend } from "./claude/backend.js";
import { createLineDecoder } from "./protocol.js";
import { createServer } from "./server.js";

const server = createServer(createClaudeBackend(), (line) => process.stdout.write(line));

const feed = createLineDecoder(
  (m) => {
    void server.handle(JSON.stringify(m));
  },
  (line) => console.error(`sidecar: ignoring malformed line (${line.length} bytes)`),
);

process.stdin.setEncoding("utf8");
process.stdin.on("data", feed);
process.stdin.on("end", () => process.exit(0));
