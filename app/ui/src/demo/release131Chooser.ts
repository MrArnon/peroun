import type { AgentAccountRow, AuthStatus } from "../agent-types";
import { until } from "./drive";
import { SIGNED_OUT_CONNECTIONS } from "./release131";
import type { DemoScene } from "./scenes";

type Base = Omit<DemoScene, "live" | "history" | "layout">;

/** Scenes of the 1.3.1 release: where to sign in, and the agent's guide. */
export const R131_CHOOSER_STATES = ["p14-sign-in-chooser", "p14-agent-guide"] as const;
export type R131ChooserState = (typeof R131_CHOOSER_STATES)[number];

export const R131_CHOOSER_TITLES: Record<R131ChooserState, string> = {
  "p14-sign-in-chooser": "Where to sign in: the default agent and the other agents",
  "p14-agent-guide": "Signing another agent in through its terminal",
};

export const isR131ChooserState = (s: string): s is R131ChooserState =>
  (R131_CHOOSER_STATES as readonly string[]).includes(s);

const row = (over: Partial<AgentAccountRow> & { id: string }): AgentAccountRow => ({
  command: over.id,
  kind: "own",
  ready: true,
  missing: null,
  unavailable: null,
  why: null,
  step: null,
  signOut: null,
  ...over,
});

const FOLDER_ROW = row({
  id: "codex-acp",
  kind: "folder",
  why: "It keeps its sign-in in a folder Peroun gives it, so it can have more than one account.",
});
const OWN_ROWS = [
  row({
    id: "copilot",
    why: "It keeps its sign-in outside any folder Peroun can give it and has no sign-in status command.",
    signOut: "Run `copilot`, then type /logout.",
  }),
  row({
    id: "gemini",
    why: "It has no sign-in status command and signs in only in its own screen.",
    step: "Choose the sign-in with your account. If it starts without asking, type /auth.",
  }),
  row({ id: "opencode", ready: false, unavailable: "Not installed" }),
];
const OWN_STATUS: Record<string, AuthStatus> = {
  copilot: { state: "unauthenticated", account: null },
  gemini: { state: "unknown", account: null },
};

// A second account in a folder of its own, beside the default agent's connections.
const FOLDER_CONNECTION = {
  id: "demo-agent-folder",
  name: "Second account",
  kind: { type: "agentAccount" as const, agent: "codex-acp" },
  models: null,
  hasSecret: false,
};

// What the agent's sign-in prints in its terminal, the address the guide then shows with Copy.
const GUIDE_URL = "https://sign-in.example.test/device";
const GUIDE_TAB = {
  title: "Sign in: codex-acp",
  login: true,
  text: `Open this address and enter the code below:\r\n${GUIDE_URL}\r\nCode: DEMO-0000\r\n`,
  url: GUIDE_URL,
};

export function r131ChooserScene(state: R131ChooserState, _base: Base, chat: DemoScene): DemoScene {
  const chooser = state === "p14-sign-in-chooser";
  return {
    ...chat,
    profiles: [...chat.profiles, FOLDER_CONNECTION],
    accountRows: chooser ? [FOLDER_ROW, ...OWN_ROWS] : [FOLDER_ROW],
    ownStatus: chooser ? OWN_STATUS : {},
    connectionStatus: SIGNED_OUT_CONNECTIONS,
    ...(chooser ? {} : { release11: { signInTab: GUIDE_TAB } }),
  };
}

// Every "Sign in…" opens the chooser first; this picks the entry it focused.
export async function pickWhere(): Promise<void> {
  const entry = await until(() => {
    const at = document.activeElement;
    return at instanceof HTMLButtonElement && at.matches(".sign-in-chooser [data-entry]")
      ? at
      : null;
  });
  entry.click();
}
