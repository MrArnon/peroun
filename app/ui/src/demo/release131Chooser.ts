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

export function r131ChooserScene(
  _state: R131ChooserState,
  _base: Base,
  chat: DemoScene,
): DemoScene {
  return chat;
}
