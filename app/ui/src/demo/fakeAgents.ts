import type {
  AgentDescription,
  AgentEvent,
  AgentMode,
  AuthMethod,
  AuthStatus,
  ConfigOption,
} from "../agent-types";
import type { AgentInfo, HistoryReport } from "../api";

/** Where the new session dialog keeps the agent picked last. */
export const AGENT_KEY = "peroun.agent";

export const DEMO_AGENTS: AgentInfo[] = [
  {
    id: "beta-agent",
    name: "beta-agent",
    command: "beta-agent",
    found: "/usr/local/bin/beta-agent",
    chosen: null,
    hint: null,
    licence: "Apache-2.0",
    custom: false,
    consented: true,
  },
  {
    id: "gamma-agent",
    name: "gamma-agent",
    command: "gamma-agent",
    found: null,
    chosen: null,
    hint: "npm install -g gamma-agent",
    licence: "MIT",
    custom: false,
    consented: false,
  },
  {
    id: "custom-delta",
    name: "Local agent",
    command: "delta-agent --stdio",
    found: null,
    chosen: null,
    hint: null,
    licence: null,
    custom: true,
    consented: false,
  },
];

/** The agents' list and what their sessions answer to sign-in, modes and options. */
export type AgentsFake = {
  list: AgentInfo[];
  methods?: AuthMethod[];
  modes?: { current: string | null; modes: AgentMode[] };
  options?: ConfigOption[];
  /** Each agent's declared sign-in state, by id; an agent without one declares none. */
  status?: Record<string, AuthStatus>;
};

const DESCRIPTION: AgentDescription = {
  protocolVersion: 1,
  name: "beta-agent",
  version: "0.4.2",
  loadSession: true,
  listSessions: true,
  resumeSession: true,
  closeSession: false,
  images: true,
  authMethods: [],
  authStatus: false,
  logout: false,
};

export const DEMO_ACCOUNT = "demo.person@example.invalid";

const SESSIONS: HistoryReport = { supported: true, count: 3, truncated: false, dropped: 0 };

const COMMANDS = new Set([
  "agents_list",
  "agents_describe",
  "agents_refresh_history",
  "agents_pick_program",
  "agents_forget",
  "agent_authenticate",
  "agent_set_agent_mode",
  "agent_set_config",
  "agents_auth_status",
  "agents_sign_in",
  "agents_sign_out",
  "agents_sign_in_terminal",
  "agent_sign_in_terminal",
]);

export const isAgentsCommand = (cmd: string) => COMMANDS.has(cmd);

type Args = Record<string, unknown> | undefined;
type Send = (key: string, event: AgentEvent) => void;

export function agentsCommand(cmd: string, args: Args, fake: AgentsFake, send: Send): unknown {
  const key = String(args?.key);
  switch (cmd) {
    case "agents_list":
      return { agents: fake.list, notice: null };
    case "agents_describe": {
      const declared = fake.status?.[String(args?.id)];
      return {
        ...DESCRIPTION,
        authMethods: fake.methods ?? [],
        authStatus: !!declared,
        logout: !!declared,
      };
    }
    case "agents_auth_status":
      return fake.status?.[String(args?.id)] ?? { state: "notDeclared", account: null };
    case "agents_sign_in": {
      const id = String(args?.id);
      if (fake.status?.[id]) fake.status[id] = { state: "authenticated", account: DEMO_ACCOUNT };
      return null;
    }
    case "agents_sign_out": {
      const id = String(args?.id);
      if (fake.status?.[id]) fake.status[id] = { state: "unauthenticated", account: null };
      return { supported: !!fake.status?.[id], done: !!fake.status?.[id] };
    }
    case "agents_sign_in_terminal":
    case "agent_sign_in_terminal":
      return null;
    case "agents_refresh_history":
      return SESSIONS;
    case "agents_pick_program":
      return null;
    case "agent_authenticate":
      send(key, { kind: "notice", text: "Signing in did not finish: the demo has no browser" });
      if (fake.methods) send(key, { kind: "authRequired", methods: fake.methods });
      return null;
    case "agent_set_agent_mode": {
      if (!fake.modes) return null;
      fake.modes = { ...fake.modes, current: String(args?.modeId) };
      send(key, { kind: "agentModes", configId: null, ...fake.modes });
      return null;
    }
    case "agent_set_config": {
      const id = String(args?.configId);
      fake.options = fake.options?.map((o) =>
        o.id !== id
          ? o
          : o.type === "boolean"
            ? { ...o, current: args?.value === true }
            : { ...o, current: String(args?.value) },
      );
      if (fake.options) send(key, { kind: "configOptions", options: fake.options });
      return null;
    }
    default:
      return null;
  }
}
