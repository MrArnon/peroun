import type { SessionRef } from "../agent-types";
import { COLLAPSE_DEFAULT_KEY } from "../groupPrefs";
import { dir } from "./parts";
import { TRANSCRIPT } from "./releaseData";
import type { DemoScene } from "./scenes";

type Base = Omit<DemoScene, "live" | "history" | "layout">;

/** Scenes of the 1.3.0 release: the quit question and the interrupted sessions. */
export const R130_QUIT_STATES = ["p13-quit-dialog", "p13-interrupted"] as const;
export type R130QuitState = (typeof R130_QUIT_STATES)[number];

export const R130_QUIT_TITLES: Record<R130QuitState, string> = {
  "p13-quit-dialog": "Quit while two sessions work and one waits on you",
  "p13-interrupted": "A past session a quit cut off: its line and its row's mark",
};

export const isR130QuitState = (s: string): s is R130QuitState =>
  (R130_QUIT_STATES as readonly string[]).includes(s);

export const UNFINISHED: SessionRef[] = [
  {
    key: "demo-alpha",
    name: "Make the config loader ignore blank lines",
    kind: "chat",
    state: "working",
    at: null,
  },
  { key: "demo-beta", name: "Review the release script", kind: "chat", state: "waiting", at: null },
  { key: "demo-gamma", name: "Watch the tests", kind: "terminal", state: "working", at: null },
];

export const CUT_OFF = "Explain the cache eviction order";

export function r130QuitScene(
  state: R130QuitState,
  base: Base,
  chat: DemoScene,
  now: number,
): DemoScene {
  if (state === "p13-quit-dialog") return chat;
  return {
    ...chat,
    transcripts: { h2: TRANSCRIPT },
    storage: { ...base.storage, [COLLAPSE_DEFAULT_KEY]: "false" },
    interrupted: [
      {
        agentId: "claude-code",
        folder: dir("alpha"),
        profileId: null,
        agentSessionId: "h2",
        startedAt: now - 5 * 3_600_000,
        quit: true,
      },
    ],
  };
}
