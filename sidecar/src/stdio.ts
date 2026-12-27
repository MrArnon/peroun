import type { AgentBackend } from "./backend.js";
import { createLineDecoder, encode, requestIdOf } from "./protocol.js";
import { createServer, type Server, type ServerExtra } from "./server.js";

const INVALID_REQUEST = -32600;
const TOO_LONG = "The message is too long to send.";

export interface Input {
  setEncoding(encoding: "utf8"): unknown;
  on(event: "data", cb: (chunk: string) => void): unknown;
  on(event: "end", cb: () => void): unknown;
}

export interface Output {
  write(line: string, cb?: () => void): unknown;
  on(event: "error", cb: (e: Error & { code?: string }) => void): unknown;
}

export interface StdioOptions {
  exit: (code: number) => void;
  log: (message: string) => void;
  extra?: ServerExtra;
  onServer?: (server: Server) => void;
}

// Resolves once input has ended, sessions closed, in-flight requests finished and output drained.
export function runStdio(
  input: Input,
  output: Output,
  backend: AgentBackend,
  { exit, log, extra, onServer }: StdioOptions,
): Promise<void> {
  const server = createServer(
    backend,
    (line) => {
      output.write(line);
    },
    extra,
  );
  onServer?.(server);
  const pending = new Set<Promise<void>>();

  output.on("error", (e) => {
    if (e.code !== "EPIPE") log("sidecar: output error");
    exit(e.code === "EPIPE" ? 0 : 1);
  });

  const decode = createLineDecoder(
    (m) => track(server.handle(JSON.stringify(m))),
    (line) => {
      log(`sidecar: ignoring malformed line (${line.length} bytes)`);
    },
    (head) => {
      const id = requestIdOf(head);
      if (id === null) return;
      output.write(
        encode({ jsonrpc: "2.0", id, error: { code: INVALID_REQUEST, message: TOO_LONG } }),
      );
    },
  );

  function track(p: Promise<void>) {
    const guarded = p.catch(() => log("sidecar: request failed"));
    pending.add(guarded);
    void guarded.then(() => pending.delete(guarded));
  }

  input.setEncoding("utf8");
  input.on("data", decode);
  return new Promise((resolve) => {
    input.on("end", async () => {
      // Sessions and agents stop at once; a request still waiting would only delay them.
      const closing = server.closeAll();
      while (pending.size > 0) await Promise.all([...pending]);
      await closing;
      output.write("", () => {
        exit(0);
        resolve();
      });
    });
  });
}
