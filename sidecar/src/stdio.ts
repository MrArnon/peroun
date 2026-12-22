import type { AgentBackend } from "./backend.js";
import { createLineDecoder } from "./protocol.js";
import { createServer } from "./server.js";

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
}

// Resolves once input has ended, in-flight requests finished, sessions closed and output drained.
export function runStdio(
  input: Input,
  output: Output,
  backend: AgentBackend,
  { exit, log }: StdioOptions,
): Promise<void> {
  const server = createServer(backend, (line) => {
    output.write(line);
  });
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
      while (pending.size > 0) await Promise.all([...pending]);
      await server.closeAll();
      output.write("", () => {
        exit(0);
        resolve();
      });
    });
  });
}
