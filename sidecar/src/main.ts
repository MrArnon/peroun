import { createClaudeBackend } from "./claude/backend.js";
import { runStdio } from "./stdio.js";

process.on("unhandledRejection", () => console.error("sidecar: unhandled rejection"));

void runStdio(process.stdin, process.stdout, createClaudeBackend(), {
  exit: (code) => {
    process.exitCode = code;
    process.stdin.pause();
  },
  log: (message) => console.error(message),
});
