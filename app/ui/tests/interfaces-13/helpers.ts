import { vi } from "vitest";
import { mocks } from "../workspace/helpers";

export type NodeState = "ok" | "missing" | "tooOld" | "pastEndOfLife" | "endingSoon" | "unreadable";

export const nodeStatusOf = (state: NodeState) => ({
  state,
  path: state === "missing" ? null : "/fake/bin/node",
  version: state === "missing" ? null : state === "tooOld" ? "20.11.1" : "22.12.0",
  major: state === "missing" ? null : state === "tooOld" ? 20 : 22,
  endOfLife: state === "missing" ? null : "2027-04-30",
  searched: ["/fake/bin", "/fake/home/fake/.volta/bin"],
});

// The calls 1.3.0 adds, answered as a quiet machine would.
export const install13 = (node: NodeState = "ok") => {
  mocks.nodeStatus = vi.fn().mockResolvedValue(nodeStatusOf(node));
  mocks.activityReport = vi.fn().mockResolvedValue(undefined);
  mocks.powerState = vi.fn().mockResolvedValue({ held: false, working: 0, note: null });
  mocks.onPowerState = vi.fn(() => () => {});
  mocks.interruptedList = vi.fn().mockResolvedValue([]);
  mocks.interruptedDismiss = vi.fn().mockResolvedValue(undefined);
  mocks.notifySend = vi.fn().mockResolvedValue({ outcome: "sent" });
  mocks.agentHistory ??= vi.fn().mockResolvedValue([]);
  mocks.sessionParent ??= vi.fn().mockResolvedValue(null);
};

export const settle = (ms = 100) => new Promise((r) => setTimeout(r, ms));

// Keys of the working terminal tabs a workspace state keeps, whatever collection holds them.
export const workingOf = (state: unknown): string[] => {
  const held = (state as { terminalWorking?: unknown } | null)?.terminalWorking;
  if (held === undefined || held === null) return [];
  if (Array.isArray(held)) return [...held].map(String).sort();
  if (held instanceof Set) return [...held].map(String).sort();
  if (held instanceof Map)
    return [...held.entries()]
      .filter(([, on]) => on)
      .map(([k]) => k)
      .sort();
  return Object.entries(held as Record<string, unknown>)
    .filter(([, on]) => Boolean(on))
    .map(([k]) => k)
    .sort();
};

export const pastRow = (over: Record<string, unknown> = {}) => ({
  id: "fake-past-0001",
  parentId: null,
  title: "Fake past work",
  cwd: "/fake/dir",
  projectCwd: "/fake/dir",
  gitBranch: null,
  updatedMs: 100,
  userMessages: 1,
  childCount: 0,
  agent: "claude-code",
  agentSessionId: "fake-past-0001",
  listed: false,
  ...over,
});
