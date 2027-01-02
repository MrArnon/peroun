import { act } from "@testing-library/react";
import { type Mock, vi } from "vitest";
import type { FileDiff } from "../../src/api";
import type { Preview } from "../../src/config/types";
import { mocks } from "../workspace/helpers";

export type TerminalAttention = { tab: string | null; kind: "waiting" | "finished" };

type Shared = {
  fake: Record<string, Mock>;
  heard: ((e: TerminalAttention) => void)[];
  raw: ((ev: { event: string; id: number; payload: unknown }) => void)[];
};

// On the global object so a factory's fresh import and the suite read the same fakes.
const holder = globalThis as { __perounTerminalNotify?: Shared };
holder.__perounTerminalNotify ??= { fake: {}, heard: [], raw: [] };
const shared: Shared = holder.__perounTerminalNotify;

export const fake: Record<string, Mock> = shared.fake;

export const NAMES = [
  "notifyHooksPreview",
  "notifyHooksApply",
  "notifyOthersSet",
  "notifyHooksState",
  "onTerminalAttention",
] as const;

export const HELPER = "/fake/app/peroun-notify";
export const SETTINGS_PATH = "/fake/home/fake/.fake-agent/settings.json";
export const MAIN_SWITCH = "Also notify for agent sessions in terminals";
export const OTHERS_SWITCH = "Also from other terminals";

export const resetFakes = (state = { on: false, others: false }) => {
  shared.heard.length = 0;
  shared.raw.length = 0;
  fake.notifyHooksState = vi.fn().mockResolvedValue(state);
  fake.notifyHooksPreview = vi.fn((on: boolean) => Promise.resolve(notifyPreview(on)));
  fake.notifyHooksApply = vi.fn().mockResolvedValue(undefined);
  fake.notifyOthersSet = vi.fn().mockResolvedValue(undefined);
  fake.onTerminalAttention = vi.fn((cb: (e: TerminalAttention) => void) => {
    shared.heard.push(cb);
    return () => {
      const i = shared.heard.indexOf(cb);
      if (i >= 0) shared.heard.splice(i, 1);
    };
  });
  for (const name of NAMES) mocks[name] = fake[name];
  mocks.notifySend = vi.fn().mockResolvedValue({ outcome: "sent" });
};

const forward =
  (name: (typeof NAMES)[number]) =>
  (...args: unknown[]) =>
    fake[name](...args);

export const agentsApiMock = async (original: () => Promise<Record<string, unknown>>) => {
  const real = await original();
  const out: Record<string, unknown> = { ...real };
  for (const name of NAMES) out[name] = forward(name);
  return out;
};

export const eventMock = () => ({
  listen: vi.fn(
    async (
      name: string,
      handler: (ev: { event: string; id: number; payload: unknown }) => void,
    ) => {
      if (name === "terminal-attention") shared.raw.push(handler);
      return () => {};
    },
  ),
  emit: vi.fn(async () => {}),
});

export const listening = () => shared.heard.length + shared.raw.length;

export const emitAttention = (e: TerminalAttention | Record<string, unknown>) =>
  act(() => {
    if (shared.heard.length > 0) {
      for (const cb of [...shared.heard]) cb(e as TerminalAttention);
    } else {
      for (const cb of [...shared.raw]) cb({ event: "terminal-attention", id: 1, payload: e });
    }
  });

const line = (op: "+" | "-", text: string, n: number) =>
  op === "+" ? { op, text, oldNo: null, newNo: n } : { op, text, oldNo: n, newNo: null };

export function notifyPreview(on: boolean, previewId = `fake-notify-preview-${on ? "on" : "off"}`) {
  const op = on ? "+" : "-";
  const texts = [
    '    "Notification": [',
    `      { "hooks": [{ "type": "command", "command": "\\"${HELPER}\\" waiting" }] }`,
    "    ],",
    '    "Stop": [',
    `      { "hooks": [{ "type": "command", "command": "\\"${HELPER}\\" finished" }] }`,
    "    ],",
    '    "UserPromptSubmit": [',
    `      { "hooks": [{ "type": "command", "command": "\\"${HELPER}\\" working" }] }`,
    "    ]",
  ];
  const diff = {
    path: "settings.json",
    status: "modified",
    binary: false,
    tooLarge: false,
    hunks: [
      {
        id: "0123456789abcdef",
        oldStart: 1,
        oldLines: on ? 2 : 11,
        newStart: 1,
        newLines: on ? 11 : 2,
        header: on ? "@@ -1,2 +1,11 @@" : "@@ -1,11 +1,2 @@",
        lines: [
          { op: " ", text: '  "hooks": {', oldNo: 1, newNo: 1 },
          ...texts.map((t, i) => line(op, t, i + 2)),
          { op: " ", text: "  }", oldNo: on ? 2 : 11, newNo: on ? 11 : 2 },
        ],
      },
    ],
  } as unknown as FileDiff;
  const preview: Preview = {
    previewId,
    label: "settings.json",
    path: SETTINGS_PATH,
    diff: diff as unknown as Preview["diff"],
    problems: [],
    warnings: [],
    commands: on ? [`"${HELPER}" working`, `"${HELPER}" waiting`, `"${HELPER}" finished`] : [],
    reach: { sessions: 0, restart: 0, categories: [] },
  };
  return preview;
}
