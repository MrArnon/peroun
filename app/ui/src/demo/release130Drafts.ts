import type { DemoScene } from "./scenes";

type Base = Omit<DemoScene, "live" | "history" | "layout">;

/** Scenes of the 1.3.0 release: the continue at a limit's reset, the drafts and the sounds. */
export const R130_DRAFTS_STATES = [] as const;
export type R130DraftsState = (typeof R130_DRAFTS_STATES)[number];

export const R130_DRAFTS_TITLES: Record<R130DraftsState, string> = {};

export const isR130DraftsState = (s: string): s is R130DraftsState =>
  (R130_DRAFTS_STATES as readonly string[]).includes(s);

export function r130DraftsScene(
  _state: R130DraftsState,
  _base: Base,
  chat: DemoScene,
  _now: number,
): DemoScene {
  return chat;
}
