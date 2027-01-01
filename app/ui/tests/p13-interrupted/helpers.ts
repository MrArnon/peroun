import { act } from "@testing-library/react";
import type { ReactElement } from "react";
import { vi } from "vitest";
import type { SessionRow } from "../../src/api";
import { p13Api } from "../p13-quit/helpers";
import { mocks, resetApi } from "../workspace/helpers";

export const QUIT_LINE = "Interrupted when Peroun quit";
export const CRASH_LINE = "Interrupted: Peroun stopped unexpectedly";
export const FILL = "Continue where you stopped.";
export const NO_RESUME = "This agent cannot resume a session";
export const DELETED = "This connection was deleted";
export const FOLDER = "/fake/alpha";
export const T0 = 1_800_000_000_000;

export type Record13 = {
  agentId: string;
  agentSessionId: string;
  folder: string;
  profileId: string | null;
  startedAt: number;
  quit: boolean;
};

export const record = (over: Partial<Record13> = {}): Record13 => ({
  agentId: "fake-agent",
  agentSessionId: "fake-sid-1",
  folder: FOLDER,
  profileId: null,
  startedAt: T0,
  quit: true,
  ...over,
});

// Another agent's listed row, as the resume panel gets it.
export const listedRow = (sid = "fake-sid-1", over: Record<string, unknown> = {}): SessionRow =>
  ({
    id: `acp:fake-agent:${sid}`,
    parentId: null,
    title: `Fake listed ${sid}`,
    cwd: FOLDER,
    gitBranch: null,
    updatedMs: 100,
    userMessages: 1,
    childCount: 0,
    agent: "fake-agent",
    agentSessionId: sid,
    listed: true,
    connection: "inherit",
    ...over,
  }) as unknown as SessionRow;

// The default agent's history row, which names its agent `claude-code`.
export const defaultRow = (sid = "fake-sid-1", over: Record<string, unknown> = {}): SessionRow =>
  ({
    id: sid,
    parentId: null,
    title: "Fake past work",
    cwd: FOLDER,
    gitBranch: null,
    updatedMs: 100,
    userMessages: 1,
    childCount: 0,
    agent: "claude-code",
    agentSessionId: sid,
    listed: false,
    ...over,
  }) as unknown as SessionRow;

export type LineProps = {
  row: SessionRow;
  canResume: boolean;
  onResume: () => void;
  onResumeAndFill: (text: string) => void;
};
export type MarkProps = { agentId: string; folder: string; agentSessionId: string; id: string };

const pick = <T>(mod: Record<string, unknown>, name: string) => (mod[name] ?? mod.default) as T;

// A fresh module graph per test: the list is asked once per window, so each test is a window.
export const loadLine = async (records: Record13[]) => {
  vi.resetModules();
  resetApi();
  p13Api();
  mocks.interruptedList = vi.fn().mockResolvedValue(records);
  await import("../../src/api");
  const line = (await import("../../src/agents/InterruptedLine")) as Record<string, unknown>;
  const marks = (await import("../../src/workspace/interruptedMarks")) as Record<string, unknown>;
  return {
    Line: pick<(p: LineProps) => ReactElement>(line, "InterruptedLine"),
    Mark: pick<(p: MarkProps) => ReactElement>(marks, "InterruptedMark"),
  };
};

export const flush = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 30));
  });
