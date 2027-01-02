import type { AccountStatus, AgentAccountRow, AgentEvent, AuthStatus } from "../agent-types";
import type { AgentInfo, HostEntry, LiveSession, Profile } from "../api";
import type { Layout } from "../workspace/store";
import { chatTab, history, live, ready } from "./parts";
import type { DemoScene } from "./scenes";

type Base = Omit<DemoScene, "live" | "history" | "layout">;

/** Scenes of the 1.3.1 release: an agent connection and agents side by side. */
export const R131_STATES = ["p14-agent-connection", "p14-side-by-side", "p14-needs-codex"] as const;
export type R131State = (typeof R131_STATES)[number];

export const R131_TITLES: Record<R131State, string> = {
  "p14-agent-connection": "Another agent's connection in a folder of its own",
  "p14-side-by-side": "Sessions of four agents side by side, each with its own sign-in",
  "p14-needs-codex": "The connection form when an agent's companion program is missing",
};

export const isR131State = (s: string): s is R131State =>
  (R131_STATES as readonly string[]).includes(s);

const FOLDER_WHY =
  "It keeps its sign-in in a folder Peroun gives it, so it can have more than one account.";
const SCREEN_WHY = "It has no sign-in status command and signs in only in its own screen.";

const row = (over: Partial<AgentAccountRow> & { id: string }): AgentAccountRow => ({
  command: over.id,
  kind: "own",
  ready: true,
  missing: null,
  unavailable: null,
  why: SCREEN_WHY,
  step: null,
  signOut: null,
  ...over,
});

// The table's order, as a system with three of the agents installed answers it.
const ROWS: AgentAccountRow[] = [
  row({ id: "codex-acp", kind: "folder", why: FOLDER_WHY }),
  row({
    id: "gemini",
    step: "Choose the sign-in with your account. If it starts without asking, type /auth.",
  }),
  row({
    id: "copilot",
    why: "It keeps its sign-in outside any folder Peroun can give it and has no sign-in status command.",
    signOut: "Run `copilot`, then type /logout.",
  }),
  row({ id: "opencode", ready: false, unavailable: "Not installed", why: null }),
  row({ id: "qwen", ready: false, unavailable: "Not installed", why: null }),
  row({ id: "vibe-acp", ready: false, missing: "vibe" }),
  row({ id: "kimi", kind: "folder", ready: false, unavailable: "Not installed", why: FOLDER_WHY }),
];

// A system with the agent's program but not the companion that signs it in.
const NEEDS_COMPANION: AgentAccountRow[] = ROWS.map((r) =>
  r.id === "codex-acp" ? { ...r, ready: false, missing: "codex" } : r,
);

const OWN_STATUS: Record<string, AuthStatus> = {
  copilot: { state: "unknown", account: null },
  gemini: { state: "notChecked", account: null },
};

const SIGNED_OUT: AccountStatus = { state: "signedOut", kind: null, routed: null };
// Not signed in yet, so each connection's row offers "Sign in…".
export const SIGNED_OUT_CONNECTIONS = { inherit: SIGNED_OUT, "demo-subscription": SIGNED_OUT };

const profile = (id: string, name: string, kind: Profile["kind"]): Profile => ({
  id,
  name,
  kind,
  models: null,
  hasSecret: false,
});

const CONNECTIONS: Profile[] = [
  profile("demo-subscription", "Personal subscription", {
    type: "account",
    signIn: "subscription",
  }),
  profile("demo-folder-1", "Second account", { type: "agentAccount", agent: "codex-acp" }),
];

const agentInfo = (id: string): AgentInfo => ({
  id,
  name: id,
  command: id,
  found: `/usr/local/bin/${id}`,
  chosen: null,
  hint: "npm",
  licence: "Apache-2.0",
  custom: false,
  consented: true,
});

const prompt = (text: string): HostEntry => ({ kind: "userPrompt", text });

const reply = (id: string, text: string): AgentEvent => ({
  kind: "textDelta",
  messageId: `m-${id}`,
  text,
});

const onAgent = (name: string, agentId: string | null, profileId: string | null): LiveSession => ({
  ...live(name, "running", profileId, agentId ? null : "auto"),
  ...(agentId ? { agentId } : {}),
});

// One session per agent, each on its own sign-in: a connection, a folder, and two own setups.
const SIDE_BY_SIDE: [string, string | null, string | null, string][] = [
  ["alpha", null, "demo-subscription", "Sketching the release notes from the changelog."],
  ["beta", "codex-acp", "demo-folder-1", "Reading the retry helper before the change."],
  ["gamma", "copilot", null, "Listing the failing checks of the last run."],
  ["delta", "gemini", null, "Comparing the two config loaders."],
];

const grid: Layout = {
  panes: SIDE_BY_SIDE.map(([name]) => ({ tabs: [chatTab(name)], active: chatTab(name) })),
  focus: 0,
};

export function r131Scene(state: R131State, base: Base, chat: DemoScene): DemoScene {
  const profiles = [...base.profiles, ...CONNECTIONS];
  const seeds = { accountRows: ROWS, ownStatus: OWN_STATUS };
  const connectionStatus = SIGNED_OUT_CONNECTIONS;
  if (state === "p14-agent-connection") return { ...chat, ...seeds, profiles, connectionStatus };
  if (state === "p14-needs-codex")
    return { ...chat, ...seeds, accountRows: NEEDS_COMPANION, connectionStatus };
  return {
    ...base,
    ...seeds,
    profiles,
    agents: { list: ["codex-acp", "copilot", "gemini"].map(agentInfo) },
    live: SIDE_BY_SIDE.map(([name, agent, profileId]) => onAgent(name, agent, profileId)),
    history: Object.fromEntries(
      SIDE_BY_SIDE.map(([name, , , text]) => [
        `demo-${name}`,
        history(ready(name), prompt("Go on where we stopped."), reply(name, text)),
      ]),
    ),
    layout: grid,
  };
}
