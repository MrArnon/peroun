import { query } from "@anthropic-ai/claude-agent-sdk";
import { createAcpBackend } from "./acp/backend.js";
import { describe, listSessions } from "./acp/list.js";
import { setProcessReporter, stopAllAgents } from "./acp/processes.js";
import { claudeVersion, createClaudeBackend, type QueryFn } from "./claude/backend.js";
import { resolveConfig } from "./claude/config.js";
import { readAgentSettings } from "./claude/settings.js";
import type { AgentLaunch } from "./protocol.js";
import { runStdio } from "./stdio.js";

process.on("unhandledRejection", () => console.error("sidecar: unhandled rejection"));

// Taken before any query: the bundled library marks `process.env` with its own variables.
const startEnv: NodeJS.ProcessEnv = { ...process.env };
const tools = {
  listSessions: (agent: AgentLaunch, cwd: string) => listSessions(agent, cwd, { env: startEnv }),
  describe: (agent: AgentLaunch, cwd: string) => describe(agent, cwd, { env: startEnv }),
};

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
  extra: {
    acp: createAcpBackend({ env: startEnv }),
    tools,
    stopAgents: stopAllAgents,
    config: { resolve: (cwd: string) => resolveConfig(cwd) },
  },
  onServer: (server) => setProcessReporter(server.processReport),
});
