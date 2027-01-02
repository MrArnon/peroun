import type { AccountChoice, AccountStatus, AgentEvent, PlanLimit } from "../agent-types";
import type { AgentHistoryEntry, LiveSession, Preview, Profile } from "../api";
import type { Layout } from "../workspace/store";
import type { Release11ExtraFake } from "./fakeRelease11Extra";
import { chatTab, history, live, ready } from "./parts";
import { reply, SHELL_TEXT } from "./release11Data";
import { models } from "./releaseData";
import type { DemoScene } from "./scenes";
import { diffOf } from "./viewerDiff";

/** Scenes of Goals 21 to 23: plan limits, the default agent's account, agents in terminals. */
export const EXTRA_STATES = [
  "p10-plan-limits",
  "p10-account-sign-in",
  "p10-terminal-notify",
] as const;
export type ExtraState = (typeof EXTRA_STATES)[number];

export const EXTRA_TITLES: Record<ExtraState, string> = {
  "p10-plan-limits":
    "A nearly used and a reached plan limit, the popover open; ?view=connections: Connections' last values",
  "p10-account-sign-in":
    "Connections: the routed line, Default, Make default and a sign-in waiting; ?view=first-run: the first-run card",
  "p10-terminal-notify":
    "A terminal tab marked Needs you and the status bar's count; ?view=settings: the switch's three entries",
};

/** The `view` of the page's address, for a scene shown in more than one view. */
export const demoView = (): string | null => {
  try {
    return new URLSearchParams(globalThis.location?.search ?? "").get("view");
  } catch {
    return null;
  }
};

type Base = Omit<DemoScene, "live" | "history" | "layout">;

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

export const WORK = "demo-work";
export const SPARE = "demo-spare";
export const ROUTED_HOST = "gateway.example.test";
export const SIGN_IN_URL = "https://example.invalid/oauth/authorize?code=demo-only";
export const NOTIFY_SHELL = "demo-shell-notify";
export const HOOKS_PATH = "/home/demo/.agent/settings.json";
const HELPER = "/opt/demo/peroun/peroun-notify";

const account = (id: string, name: string, signIn: "subscription" | "organization"): Profile => ({
  id,
  name,
  kind: { type: "account", signIn },
  models: null,
  hasSecret: false,
});

const ACCOUNTS = [
  account(WORK, "Work account", "subscription"),
  account(SPARE, "Spare account", "organization"),
];

export const CHOICES: AccountChoice[] = [
  { id: "subscription", label: "Subscription account" },
  { id: "organization", label: "Organization account (SSO)" },
  { id: "console", label: "Developer console account" },
];

const signedIn: AccountStatus = { state: "signedIn", kind: "subscription", routed: null };
const signedOut: AccountStatus = { state: "signedOut", kind: null, routed: null };

const limit = (
  window: PlanLimit["window"],
  usedPercent: number | null,
  resetsAt: number,
  seenAt: number,
  status: PlanLimit["status"] = "allowed",
  label: string | null = null,
): PlanLimit => ({
  window,
  label,
  usedPercent,
  status,
  resetsAt: Math.floor(resetsAt / 1000),
  seenAt,
});

/** Nearly used: 6% of the 5-hour window left. */
export const lowLimits = (now: number): PlanLimit[] => [
  limit("fiveHour", 94, now + 2 * HOUR, now - 2 * MINUTE, "warning"),
  limit("sevenDay", 41, now + 3 * 24 * HOUR, now - 2 * MINUTE),
];

/** The weekly limit reached; a model's own week comes without a share, as the agent sends it. */
export const reachedLimits = (now: number): PlanLimit[] => [
  limit("fiveHour", 22, now + 4 * HOUR, now - 5 * MINUTE),
  limit("sevenDay", 100, now + 2 * 24 * HOUR, now - 5 * MINUTE, "reached"),
  limit("sevenDayModel", null, now + 2 * 24 * HOUR, now - 5 * MINUTE, "allowed", "demo-large"),
  limit(
    "overage",
    12,
    now + 6 * 24 * HOUR,
    now - 5 * MINUTE,
    "allowed",
    "seven_day_overage_included",
  ),
];

export const PLAN_ACCESS: AgentEvent = { kind: "planAccess", access: "plan", plan: "demo plan" };

const known = (limits: PlanLimit[], now: number) => JSON.stringify({ limits, seenAt: now });

const turnEnd: AgentEvent = { kind: "turnEnd", isError: false, durationMs: 1600 };

const chatOf = (name: string, prompt: string, answer: string): AgentHistoryEntry[] =>
  history(
    ready(name),
    models("demo-medium", "high"),
    { kind: "userPrompt", text: prompt },
    reply(`${name}-1`, answer),
    turnEnd,
  );

const paneOf = (names: string[]): Layout => ({
  panes: names.map((n) => ({ tabs: [chatTab(n)], active: chatTab(n) })),
  focus: 0,
});

type Session = [
  name: string,
  state: LiveSession["state"],
  profile: string | null,
  AgentHistoryEntry[],
];

const scene = (base: Base, sessions: Session[], extra: Partial<DemoScene>): DemoScene => ({
  ...base,
  live: sessions.map(([n, s, p]) => live(n, s, p)),
  history: Object.fromEntries(sessions.map(([n, , , h]) => [`demo-${n}`, h])),
  layout: paneOf(sessions.map(([n]) => n)),
  ...extra,
});

const ENTRIES_BEFORE = '{\n  "theme": "dark"\n}\n';
const ENTRIES_AFTER = [
  "{",
  '  "theme": "dark",',
  '  "hooks": {',
  '    "UserPromptSubmit": [',
  `      { "hooks": [{ "type": "command", "command": "${HELPER} working" }] }`,
  "    ],",
  '    "Notification": [',
  `      { "hooks": [{ "type": "command", "command": "${HELPER} waiting" }] }`,
  "    ],",
  '    "Stop": [',
  `      { "hooks": [{ "type": "command", "command": "${HELPER} finished" }] }`,
  "    ]",
  "  }",
  "}",
  "",
].join("\n");

const preview = (id: string, before: string, after: string, commands: string[]): Preview => ({
  previewId: id,
  label: "User settings",
  path: HOOKS_PATH,
  diff: diffOf(HOOKS_PATH, before, after, 3),
  problems: [],
  warnings: [],
  commands,
  reach: { sessions: 0, restart: 0, categories: ["hooks"] },
});

const hooks = (): NonNullable<Release11ExtraFake["hooks"]> => ({
  on: false,
  others: false,
  adding: preview("demo-hooks-add", ENTRIES_BEFORE, ENTRIES_AFTER, [
    `hooks.UserPromptSubmit: ${HELPER} working`,
    `hooks.Notification: ${HELPER} waiting`,
    `hooks.Stop: ${HELPER} finished`,
  ]),
  removing: preview("demo-hooks-remove", ENTRIES_AFTER, ENTRIES_BEFORE, []),
});

export function extraScene(state: ExtraState, base: Base, now: number): DemoScene {
  const view = demoView();
  switch (state) {
    case "p10-plan-limits":
      return scene(
        base,
        [
          ["cobalt", "ready", null, chatOf("cobalt", "Rename the export flag.", "Renamed it.")],
          ["meridian", "ready", WORK, chatOf("meridian", "Draft the notes.", "Drafted them.")],
        ],
        {
          profiles: [...base.profiles, ACCOUNTS[0]],
          storage: {
            "peroun.planLimits.inherit": known(lowLimits(now), now),
            [`peroun.planLimits.${WORK}`]: known(reachedLimits(now), now),
          },
          release11: {
            account: {
              status: { inherit: { ...signedIn }, [WORK]: { ...signedIn } },
              choices: CHOICES,
              defaultId: "inherit",
              url: SIGN_IN_URL,
            },
          },
        },
      );
    case "p10-account-sign-in": {
      const firstRun = view === "first-run";
      const sessions: Session[] = firstRun
        ? [
            [
              "nova",
              "waiting",
              null,
              history(
                { kind: "userPrompt", text: "Summarise the release notes." },
                { kind: "authRequired", methods: [], account: "inherit" },
              ),
            ],
          ]
        : [["nova", "ready", WORK, chatOf("nova", "Summarise the release notes.", "Done.")]];
      return scene(base, sessions, {
        profiles: [...base.profiles, ...ACCOUNTS],
        release11: {
          account: {
            status: {
              inherit: firstRun
                ? { ...signedOut }
                : { state: "unknown", kind: null, routed: ROUTED_HOST },
              [WORK]: { ...signedIn },
              [SPARE]: { ...signedOut },
            },
            choices: CHOICES,
            defaultId: firstRun ? "inherit" : WORK,
            url: SIGN_IN_URL,
          },
        },
      });
    }
    case "p10-terminal-notify":
      return scene(
        base,
        [["granite", "ready", null, chatOf("granite", "Build the site.", "The build passed.")]],
        {
          release11: {
            shell: { id: NOTIFY_SHELL, text: SHELL_TEXT, echo: false },
            hooks: hooks(),
          },
        },
      );
  }
}
