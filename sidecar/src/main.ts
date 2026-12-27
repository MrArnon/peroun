import { query } from "@anthropic-ai/claude-agent-sdk";
import { createAcpBackend } from "./acp/backend.js";
import { describe, listSessions } from "./acp/list.js";
import { setProcessReporter, stopAllAgents } from "./acp/processes.js";
import { claudeVersion, createClaudeBackend, type QueryFn } from "./claude/backend.js";
import { readAgentSettings } from "./claude/settings.js";
import { runStdio } from "./stdio.js";

process.on("unhandledRejection", () => console.error("sidecar: unhandled rejection"));

const backend = createClaudeBackend(
  query as unknown as QueryFn,
  claudeVersion,
  readAgentSettings,
  process.env,
);

void runStdio(process.stdin, process.stdout, backend, {
  exit: (code) => {
    process.exitCode = code;
    process.stdin.pause();
  },
  log: (message) => console.error(message),
  extra: { acp: createAcpBackend(), tools: { listSessions, describe }, stopAgents: stopAllAgents },
  onServer: (server) => setProcessReporter(server.processReport),
});
