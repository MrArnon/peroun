import type { DemoScene } from "./scenes";

type Base = Omit<DemoScene, "live" | "history" | "layout">;

/** Scenes of the 1.3.0 release: the quit question and the interrupted sessions. */
export const R130_QUIT_STATES = [] as const;
export type R130QuitState = (typeof R130_QUIT_STATES)[number];

export const R130_QUIT_TITLES: Record<R130QuitState, string> = {};

export const isR130QuitState = (s: string): s is R130QuitState =>
  (R130_QUIT_STATES as readonly string[]).includes(s);

export function r130QuitScene(
  _state: R130QuitState,
  _base: Base,
  chat: DemoScene,
  _now: number,
): DemoScene {
  return chat;
}
