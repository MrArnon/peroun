import type { AccountStatus, AgentEvent, McpLive } from "../agent-types";
import type { AgentHistoryEntry, LiveSession, Profile } from "../api";
import { EMPTY_LAYOUT, type Layout } from "../workspace/store";
import { managerScene } from "./manager";
import { chatTab, history, live, ready } from "./parts";
import { OTHER_STATES, otherSessions, PLUGIN_SERVER, reply } from "./release11Data";
import { CHOICES, demoView, SIGN_IN_URL } from "./release11Extra";
import { models } from "./releaseData";
import type { DemoScene } from "./scenes";

/** Scenes of the 1.1.1 release: the sign-in's code and guide, MCP sign-in, and the calmer start. */
export const P11_STATES = [
  "p11-sign-in-waiting",
  "p11-sign-in-code",
  "p11-sign-in-guide",
  "p11-connections",
  "p11-mcp-sign-in",
  "p11-other-folders",
  "p11-first-start",
  "p11-activity-menu",
] as const;
export type P11State = (typeof P11_STATES)[number];

export const P11_TITLES: Record<P11State, string> = {
  "p11-sign-in-waiting": "The sign-in panel waiting, Open the page again, the code part folded",
  "p11-sign-in-code":
    "The code part open with its field, Paste and the printed address; ?view=refused: the refused code",
  "p11-sign-in-guide":
    "A sign-in terminal tab with the guide beside it; ?view=no-login: the /login line first",
  "p11-connections":
    "Connections: Use my settings signed in, a fresh account not signed in, the account form's hint",
  "p11-mcp-sign-in": "The MCP tab's problem rows: Sign in on one, Reconnect on another",
  "p11-other-folders":
    "The session list with Other folders: 3 hidden and Show all; ?view=settings: the Settings row",
  "p11-first-start": "No agent history yet: the empty start and 0 sessions",
  "p11-activity-menu": "The activity bar's checklist open, two buttons hidden",
};

type Base = Omit<DemoScene, "live" | "history" | "layout">;

export const FRESH = "demo-fresh";
export const FAKE_CODE = "FAKE-CODE-0000#FAKE-STATE-0000";
export const NEEDS_SIGN_IN = "docs-search";
export const LOGIN_TITLE = "Sign in: demo-agent auth login";
export const AGENT_TITLE = "Sign in: demo-agent";
export const HIDDEN_OTHERS = ["o3", "o4", "o6"];

const LOGIN_TEXT = [
  "Opening browser to sign in…\r\n",
  "If the browser didn't open, visit:\r\n",
  `${SIGN_IN_URL}\r\n`,
  "Paste code here if prompted > ",
].join("");
const AGENT_TEXT = "demo-agent 0.0.0-demo\r\n\r\n> ";
const MCP_LOGIN_TEXT = [
  'Starting authentication for "$NAME"…\r\n',
  "https://docs.example.test/authorize?client=demo-only\r\n",
  "Waiting for authorization… (^C to cancel)\r\n",
].join("");

const signedIn: AccountStatus = { state: "signedIn", kind: "subscription", routed: null };
const signedOut: AccountStatus = { state: "signedOut", kind: null, routed: null };

const fresh: Profile = {
  id: FRESH,
  name: "Fresh account",
  kind: { type: "account", signIn: "subscription" },
  models: null,
  hasSecret: false,
};

const turnEnd: AgentEvent = { kind: "turnEnd", isError: false, durationMs: 1400 };

const chatOf = (name: string, prompt: string, answer: string): AgentHistoryEntry[] =>
  history(
    ready(name),
    models("demo-medium", "high"),
    { kind: "userPrompt", text: prompt },
    reply(`${name}-1`, answer),
    turnEnd,
  );

const paneOf = (names: string[]): Layout =>
  names.length
    ? { panes: names.map((n) => ({ tabs: [chatTab(n)], active: chatTab(n) })), focus: 0 }
    : EMPTY_LAYOUT;

type Session = [name: string, state: LiveSession["state"], AgentHistoryEntry[]];

const scene = (base: Base, sessions: Session[], extra: Partial<DemoScene> = {}): DemoScene => ({
  ...base,
  live: sessions.map(([n, s]) => live(n, s)),
  history: Object.fromEntries(sessions.map(([n, , h]) => [`demo-${n}`, h])),
  layout: paneOf(sessions.map(([n]) => n)),
  ...extra,
});

const account = (status: Record<string, AccountStatus>, refuse = false) => ({
  status,
  choices: CHOICES,
  defaultId: "inherit",
  url: SIGN_IN_URL,
  refuse,
});

const mcpRow = (name: string, status: McpLive["status"], error: string | null): McpLive => ({
  name,
  status,
  source: name.startsWith("plugin:") ? "plugin" : null,
  scope: name.startsWith("plugin:") ? null : "user",
  error,
  toolCount: 0,
  serverVersion: null,
});

export const MCP_ROWS: McpLive[] = [
  mcpRow(NEEDS_SIGN_IN, "needs-auth", null),
  mcpRow(PLUGIN_SERVER, "failed", "Connection closed"),
];

export function p11Scene(state: P11State, base: Base, now: number): DemoScene {
  const view = demoView();
  switch (state) {
    case "p11-sign-in-waiting":
    case "p11-sign-in-code":
      return scene(
        base,
        [["nova", "ready", chatOf("nova", "Summarise the release notes.", "Done.")]],
        {
          release11: {
            account: account({ inherit: { ...signedOut } }, view === "refused"),
          },
        },
      );
    case "p11-sign-in-guide":
      return scene(
        base,
        [
          [
            "nova",
            "waiting",
            history(
              { kind: "userPrompt", text: "Summarise the release notes." },
              { kind: "authRequired", methods: [], account: "inherit" },
            ),
          ],
        ],
        {
          release11: {
            account: { ...account({ inherit: { ...signedOut } }), choices: [] },
            signInTab:
              view === "no-login"
                ? { title: AGENT_TITLE, login: false, text: AGENT_TEXT, url: SIGN_IN_URL }
                : { title: LOGIN_TITLE, login: true, text: LOGIN_TEXT, url: SIGN_IN_URL },
          },
        },
      );
    case "p11-connections":
      return scene(
        base,
        [["nova", "ready", chatOf("nova", "Summarise the release notes.", "Done.")]],
        {
          profiles: [...base.profiles, fresh],
          release11: {
            account: account({ inherit: { ...signedIn }, [FRESH]: { ...signedOut } }),
          },
        },
      );
    case "p11-mcp-sign-in": {
      const ext = managerScene(now);
      ext.live = { "demo-kestrel": MCP_ROWS, "demo-lumen": [MCP_ROWS[0]] };
      return scene(
        base,
        [
          ["kestrel", "ready", chatOf("kestrel", "Search the docs.", "The docs need a sign-in.")],
          ["lumen", "ready", chatOf("lumen", "List the notes.", "I could not reach the notes.")],
        ],
        { ext, release11: { mcpLogin: { text: MCP_LOGIN_TEXT } } },
      );
    }
    case "p11-other-folders": {
      const ids = JSON.stringify(HIDDEN_OTHERS);
      return scene(
        base,
        [["alpha", "ready", chatOf("alpha", "Add a retry to the sync job.", "Added it.")]],
        {
          sessions: otherSessions(now),
          storage: { "peroun.hiddenSessions": ids, "peroun.hiddenOtherFolders": ids },
          release11: { folders: OTHER_STATES },
        },
      );
    }
    case "p11-first-start":
      return scene(base, [], { sessions: [] });
    case "p11-activity-menu":
      return scene(base, [
        ["alpha", "ready", chatOf("alpha", "Add a retry to the sync job.", "Added it.")],
      ]);
  }
}
