import type { DemoScene } from "./scenes";

type Base = Omit<DemoScene, "live" | "history" | "layout">;

/** Scenes of the 1.3.1 release: an agent connection and agents side by side. */
export const R131_STATES = ["p14-agent-connection", "p14-side-by-side"] as const;
export type R131State = (typeof R131_STATES)[number];

export const R131_TITLES: Record<R131State, string> = {
  "p14-agent-connection": "Another agent's connection in a folder of its own",
  "p14-side-by-side": "Sessions of four agents side by side, each with its own sign-in",
};

export const isR131State = (s: string): s is R131State =>
  (R131_STATES as readonly string[]).includes(s);

export function r131Scene(_state: R131State, _base: Base, chat: DemoScene): DemoScene {
  return chat;
}
