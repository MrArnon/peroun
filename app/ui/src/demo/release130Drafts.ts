import { draftKeyOf } from "../chat/drafts";
import { continueAt, scheduleContinue } from "../chat/limitContinue";
import { notePlan } from "../chat/planSeen";
import { COLLAPSE_DEFAULT_KEY } from "../groupPrefs";
import { dir, HOUR } from "./parts";
import type { DemoScene } from "./scenes";

type Base = Omit<DemoScene, "live" | "history" | "layout">;

/** Scenes of the 1.3.0 release: the continue at a limit's reset, the drafts and the sounds. */
export const R130_DRAFTS_STATES = ["p13-limit-continue", "p13-drafts"] as const;
export type R130DraftsState = (typeof R130_DRAFTS_STATES)[number];

export const R130_DRAFTS_TITLES: Record<R130DraftsState, string> = {
  "p13-limit-continue":
    "A chat stopped at its 5-hour limit, set to continue a minute after the reset",
  "p13-drafts": "Two past sessions with unsent drafts, each marked with a pencil",
};

export const isR130DraftsState = (s: string): s is R130DraftsState =>
  (R130_DRAFTS_STATES as readonly string[]).includes(s);

const MINUTE = 60_000;

const draft = (id: string, repo: string, text: string, at: number) => [
  draftKeyOf({ agent: "claude-code", folder: dir(repo), id }) ?? "",
  { text, at, attachments: false },
];

export function r130DraftsScene(
  state: R130DraftsState,
  _base: Base,
  chat: DemoScene,
  now: number,
): DemoScene {
  if (state === "p13-drafts") {
    const drafts = Object.fromEntries([
      draft("h1", "alpha", "Also retry when the server answers 503", now - 20 * MINUTE),
      draft("h3", "beta", "Keep the old keys readable for one release", now - 3 * HOUR),
    ]);
    // The pencils sit on history rows, which a first start shows folded.
    const storage = { [COLLAPSE_DEFAULT_KEY]: "false", "peroun.drafts": JSON.stringify(drafts) };
    return { ...chat, storage: { ...chat.storage, ...storage } };
  }
  // The agent's report and the press come before the app starts: no history event carries them.
  const reset = Math.floor((now + 2 * HOUR) / 1000);
  notePlan("demo-alpha", {
    kind: "planLimits",
    limits: [
      {
        window: "fiveHour",
        label: null,
        usedPercent: 100,
        status: "reached",
        resetsAt: reset,
        seenAt: now - 2 * MINUTE,
      },
    ],
  });
  scheduleContinue("demo-alpha", continueAt(reset), "", "fiveHour:null");
  return chat;
}
