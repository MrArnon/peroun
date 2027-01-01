import { vi } from "vitest";
import { mocks } from "../workspace/helpers";

export type PowerView = { held: boolean; working: number; note: string | null };

export const NOT_HELD: PowerView = { held: false, working: 0, note: null };

export const NODE_OK = {
  state: "ok",
  path: "/fake/bin/node",
  version: "24.0.0",
  major: 24,
  endOfLife: "2028-04-30",
  searched: [] as string[],
};

// Works whether the wrapper hands back the unlisten function or a promise of it.
const unlistenLike = () => {
  const off = () => {};
  return Object.assign(() => {}, {
    // biome-ignore lint/suspicious/noThenProperty: it stands in for a promise on purpose.
    then: (resolve?: (fn: () => void) => unknown, reject?: (e: unknown) => unknown) =>
      Promise.resolve(off).then(resolve, reject),
  });
};

export const power = { push: null as ((view: PowerView) => void) | null };

export function installPowerMocks(first: PowerView = NOT_HELD): void {
  power.push = null;
  mocks.powerState = vi.fn().mockResolvedValue(first);
  mocks.onPowerState = vi.fn((cb: (view: PowerView) => void) => {
    power.push = cb;
    return unlistenLike();
  });
  mocks.nodeStatus = vi.fn().mockResolvedValue(NODE_OK);
  mocks.activityReport = vi.fn().mockResolvedValue(undefined);
}
