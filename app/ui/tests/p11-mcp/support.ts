import { vi } from "vitest";
import { advance, answers, fresh, open, type Recheck, row, type Watch } from "../p10-mcp/harness";
import { mocks } from "../workspace/helpers";

export const NAME = "docs-server";
export const OTHER = "notes-server";
export const PLUGIN = "plugin:sample-plugin:docs";
export const ALPHA = "/work/alpha";
export const BETA = "/work/beta";
export const GAMMA = "/work/gamma";

// The spec's values, written out so a changed constant shows here.
export const RETRY_MS = 30_000;
export const TICK_MS = 120_000;
export const TICK_TRIES = 5;
export const SESSIONS_AT_ONCE = 8;

export const PRESS_CHECK_NOW = "Signed in elsewhere? Press Check now.";
export const NOT_CHECKED_YET = "Not checked yet. Check now lists this folder's servers.";

export const hintFor = (name: string) =>
  `In the terminal, type \`/mcp\`, pick \`${name}\` and choose its sign-in. Peroun reconnects it in your open sessions when you come back.`;

export type AutoSwitch = {
  AUTO_AUTH_RECONNECT: boolean;
  setAutoAuthReconnect: (on: boolean) => void;
};

export type Reconnect = { key: string; name: string; at: number };

export const switchOf = (recheck: unknown) => recheck as AutoSwitch;

// A fresh store and asker with the switch set, and every reconnect recorded with its time.
export const setup = async (auto: boolean) => {
  const { watch, recheck } = await fresh();
  switchOf(recheck).setAutoAuthReconnect(auto);
  const reconnects: Reconnect[] = [];
  mocks.agentMcpReconnect.mockImplementation(async (key: string, name: string) => {
    reconnects.push({ key, name, at: Date.now() });
  });
  return { watch, recheck: recheck as Recheck & AutoSwitch, reconnects };
};

export const needsAuthIn = (watch: Watch, key: string, cwd: string, name = NAME) => {
  open.set(key, cwd);
  answers.set(key, [row(name, "needs-auth")]);
  watch.setFromReady(key, cwd, [row(name, "needs-auth")]);
};

export const failedIn = (watch: Watch, key: string, cwd: string, name = OTHER) => {
  open.set(key, cwd);
  answers.set(key, [row(name, "failed", "could not reach it")]);
  watch.setFromReady(key, cwd, [row(name, "failed", "could not reach it")]);
};

export const focusWindow = () => window.dispatchEvent(new Event("focus"));
export const blurWindow = () => window.dispatchEvent(new Event("blur"));

// Long runs in small steps, so every periodic ask and its answers settle on their own turn.
export const run = async (ms: number, step = 5_000) => {
  for (let left = ms; left > 0; left -= step) await advance(Math.min(step, left));
};

export const runUntil = async (at: number) => {
  const left = at - Date.now();
  if (left > 0) await run(left, 1_000);
};

export const pairs = (list: Reconnect[]) => list.map((r) => [r.key, r.name]);

export const stubFocus = (focused: boolean) =>
  vi.spyOn(document, "hasFocus").mockReturnValue(focused);
