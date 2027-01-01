import { waitFor } from "@testing-library/react";
import type { ReactElement } from "react";
import { expect, vi } from "vitest";
import { emit, listening, QUIT } from "../edit-routing/helpers";
import { mocks } from "../workspace/helpers";

export type Ref = {
  key: string;
  name: string;
  kind: "chat" | "terminal";
  state: "working" | "waiting" | "continue";
  at: number | null;
};

export const QUIT_GUARD_KEY = "peroun.quitGuard";
export const QUIT_GUARD_ROW = "Ask before quitting while sessions work";
export const KEEP = "Keep working";
export const title = (n: number) =>
  n === 1
    ? "1 session is not finished. Quit anyway?"
    : `${n} sessions are not finished. Quit anyway?`;

export const ref = (i: number, state: Ref["state"] = "working", at: number | null = null): Ref => ({
  key: `fake-sid-${i}`,
  name: `Fake session ${i}`,
  kind: "chat",
  state,
  at,
});

const unlisten = Object.assign(() => {}, {
  // biome-ignore lint/suspicious/noThenProperty: callers may call it or await it
  then: (resolve?: (value: () => void) => unknown) => resolve?.(() => {}),
});

// The 1.3.0 wrappers the workspace may call while these tests run.
export const p13Api = () => {
  mocks.activityReport = vi.fn().mockResolvedValue(undefined);
  mocks.powerState = vi.fn().mockResolvedValue({ held: false, working: 0, note: null });
  mocks.onPowerState = vi.fn(() => unlisten);
  mocks.nodeStatus = vi.fn().mockResolvedValue({
    state: "ok",
    path: "/fake/bin/node",
    version: "v24.0.0",
    major: 24,
    endOfLife: "2028-04-30",
    searched: [],
  });
  mocks.interruptedList = vi.fn().mockResolvedValue([]);
  mocks.interruptedDismiss = vi.fn().mockResolvedValue(undefined);
  mocks.notifySend = vi.fn().mockResolvedValue(undefined);
  mocks.accountSignInUrl = vi.fn().mockResolvedValue(null);
};

export const quitWith = async (dirty: number, sessions: Ref[]) => {
  await waitFor(() => expect(listening(QUIT)).toBe(true));
  await emit(QUIT, { dirty, sessions });
};

export const loadQuitDialog = async () => {
  const mod = (await import("../../src/workspace/QuitDialog")) as Record<string, unknown>;
  return (mod.QuitDialog ?? mod.default) as (p: {
    sessions: Ref[];
    onKeep: () => void;
    onQuit: () => void;
  }) => ReactElement;
};
