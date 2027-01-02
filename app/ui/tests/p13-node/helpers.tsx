import { render } from "@testing-library/react";
import type { ComponentType } from "react";

export type Where = "start" | "settings";

export type Status = {
  state: "ok" | "missing" | "tooOld" | "pastEndOfLife" | "endingSoon" | "unreadable";
  path: string | null;
  version: string | null;
  major: number | null;
  endOfLife: string | null;
  searched: string[];
};

export const SEARCHED = ["/fake/volta/bin", "/fake/nvm/versions/node/v18.0.0/bin", "/fake/usr/bin"];

export const MISSING: Status = {
  state: "missing",
  path: null,
  version: null,
  major: null,
  endOfLife: null,
  searched: SEARCHED,
};

export const TOO_OLD: Status = {
  state: "tooOld",
  path: "/fake/bin/node",
  version: "20.11.1",
  major: 20,
  endOfLife: "2026-04-30",
  searched: SEARCHED,
};

export const ENDING_SOON: Status = {
  state: "endingSoon",
  path: "/fake/bin/node",
  version: "22.9.0",
  major: 22,
  endOfLife: "2027-04-30",
  searched: SEARCHED,
};

export const OK: Status = {
  state: "ok",
  path: "/fake/bin/node",
  version: "24.0.0",
  major: 24,
  endOfLife: "2028-04-30",
  searched: SEARCHED,
};

export const ADDRESS = "https://nodejs.org/en/download";
export const MAC_LINE = "brew install node";
export const WINDOWS_LINE = "winget install OpenJS.NodeJS.LTS";
export const LINUX_LINE =
  "Use your distribution's package if it is 22 or later, or the official one.";

// The deepest element whose text holds the words, so a line split by code spans still matches.
export const has = (text: string) => (_: string, el: Element | null) =>
  el !== null &&
  (el.textContent ?? "").includes(text) &&
  [...el.children].every((child) => !(child.textContent ?? "").includes(text));

export async function nodePanel(): Promise<ComponentType<{ where: Where; status: Status }>> {
  const mod = (await import("../../src/workspace/NodePanel")) as unknown as Record<
    string,
    ComponentType<{ where: Where; status: Status }> | undefined
  >;
  const NodePanel = mod.NodePanel ?? mod.default;
  if (!NodePanel) throw new Error("NodePanel is not exported");
  return NodePanel;
}

export async function renderPanel(where: Where, status: Status) {
  const NodePanel = await nodePanel();
  return render(<NodePanel where={where} status={status} />);
}

export function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}
