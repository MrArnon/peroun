import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";
import { install13, pastRow } from "./helpers";

type Entry = { key: string; kind: "needsYou" | "finished"; since: number };

const h = vi.hoisted(() => ({
  cycle: null as unknown as ReturnType<typeof vi.fn<(...a: unknown[]) => unknown>>,
  lines: [] as Record<string, unknown>[],
  draftKeys: [] as unknown[],
  fills: null as unknown as ReturnType<typeof vi.fn<(...a: unknown[]) => unknown>>,
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/workspace/needYouCycle", () => ({
  cycle: (...a: unknown[]) => h.cycle(...a),
  resetCycle: () => {},
}));
vi.mock("../../src/agents/InterruptedLine", async () => {
  const { createElement } = await import("react");
  const InterruptedLine = (props: Record<string, unknown>) => {
    h.lines.push(props);
    return createElement("p", { "data-slot": "InterruptedLine" }, "Fake interrupted line");
  };
  return { InterruptedLine, default: InterruptedLine };
});
vi.mock("../../src/chat/Composer", async (original) => {
  const mod = await original<Record<string, unknown>>();
  const { createElement } = await import("react");
  const Real = mod.Composer as ComponentType<Record<string, unknown>>;
  const Composer = (props: Record<string, unknown>) => {
    h.draftKeys.push(props.draftKey);
    return createElement(Real, props);
  };
  return { ...mod, Composer };
});
vi.mock("../../src/chat/drafts", async (original) => {
  const mod = await original<Record<string, unknown>>();
  return { ...mod, fillUnlessDraft: (...a: unknown[]) => h.fills(...a) };
});

await import("../../src/api");

const LAYOUT_KEY = "peroun.workspace.layout";
const T1 = 1_800_000_000_000;
const T2 = 1_800_000_005_000;
const FILL = "Continue where you stopped.";

beforeEach(() => {
  resetApi();
  install13();
  h.cycle = vi.fn(() => null);
  h.fills = vi.fn();
  h.lines.length = 0;
  h.draftKeys.length = 0;
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Element.prototype.scrollIntoView = vi.fn();
  vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const renderApp = async () => {
  const { default: App } = (await import("../../src/App")) as { default: ComponentType };
  return render(<App />);
};

const twoChats = async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: ["chat:k1", "chat:k2"], active: "chat:k2" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/fake-alpha", "ready"),
    live("k2", "/work/fake-beta", "ready"),
  ]);
  await renderApp();
  await screen.findByRole("tab", { name: /fake-alpha/ });
  await screen.findByRole("tab", { name: /fake-beta/ });
};

const at = <T,>(ms: number, run: () => T): T => {
  const clock = vi.spyOn(Date, "now").mockReturnValue(ms);
  try {
    return run();
  } finally {
    clock.mockRestore();
  }
};

const press = (mods: { altKey?: boolean } = {}) =>
  act(() => {
    fireEvent.keyDown(document.body, {
      key: mods.altKey ? "Ô" : "J",
      code: "KeyJ",
      metaKey: true,
      shiftKey: true,
      ...mods,
    });
  });

const permission = {
  kind: "permissionRequest",
  requestId: "req-fake-1",
  toolName: "Bash",
  input: { command: "echo fake" },
  canAllowAlways: false,
};

test("attention_keeps_since", async () => {
  await twoChats();
  await at(T1, () =>
    act(() => {
      listeners.agentEvent?.({ sessionKey: "k2", event: permission });
    }),
  );
  await at(T2, () => press());
  await waitFor(() => expect(h.cycle).toHaveBeenCalledTimes(1));
  const [dir, entries, now] = h.cycle.mock.calls[0] as [number, Entry[], number];
  expect(dir).toBe(1);
  expect(now).toBe(T2);
  expect(entries).toContainEqual(
    expect.objectContaining({ key: "k2", kind: "needsYou", since: T1 }),
  );
  expect(entries.some((e) => e.key === "k1")).toBe(false);
});

test("the_cycle_opens_and_focuses", async () => {
  await twoChats();
  h.cycle.mockReturnValue("k1");
  await press();
  await waitFor(() => expect(h.cycle).toHaveBeenCalledTimes(1));
  expect(h.cycle.mock.calls[0]?.[0]).toBe(1);
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: /fake-alpha/ })).toHaveAttribute(
      "aria-selected",
      "true",
    ),
  );
  await waitFor(() => {
    const focused = document.activeElement as HTMLElement | null;
    expect(focused).toHaveAccessibleName("Message");
    expect(screen.getAllByRole("textbox", { name: "Message" })).toContain(focused);
  });

  h.cycle.mockReturnValue("k2");
  await press({ altKey: true });
  await waitFor(() => expect(h.cycle).toHaveBeenCalledTimes(2));
  expect(h.cycle.mock.calls[1]?.[0]).toBe(-1);
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: /fake-beta/ })).toHaveAttribute("aria-selected", "true"),
  );

  h.cycle.mockReturnValue(null);
  await press();
  await waitFor(() => expect(h.cycle).toHaveBeenCalledTimes(3));
  expect(screen.getByRole("tab", { name: /fake-beta/ })).toHaveAttribute("aria-selected", "true");
});

const openPast = async (row = pastRow()) => {
  mocks.listSessions.mockResolvedValue([row]);
  await renderApp();
  fireEvent.click(await screen.findByRole("option", { name: "Fake past work" }));
};

const lastStart = () =>
  mocks.agentStart.mock.calls[mocks.agentStart.mock.calls.length - 1]?.[0] as
    | Record<string, unknown>
    | undefined;

test("resume_keeps_the_connection", async () => {
  await openPast(pastRow({ connection: "fake-conn" }));
  fireEvent.click(await screen.findByRole("button", { name: "Continue in chat" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(lastStart()?.resumeId).toBe("fake-past-0001");
  expect(lastStart()?.profileId).toBe("fake-conn");
});

test("a_transcript_session_mounts_the_line", async () => {
  await openPast();
  const line = await waitFor(() => {
    const el = document.querySelector('[data-slot="InterruptedLine"]');
    expect(el, "the interrupted line").not.toBeNull();
    return el as HTMLElement;
  });
  const resume = await screen.findByRole("button", { name: "Continue in chat" });
  expect(
    Boolean(line.compareDocumentPosition(resume) & Node.DOCUMENT_POSITION_FOLLOWING),
    "the line sits above the transcript",
  ).toBe(true);
  const props = h.lines.at(-1) as {
    row: { id: string };
    canResume: unknown;
    onResume: () => void;
    onResumeAndFill: (text?: string) => void;
  };
  expect(props.row.id).toBe("fake-past-0001");
  expect(typeof props.onResume).toBe("function");
  expect(typeof props.onResumeAndFill).toBe("function");

  await act(async () => props.onResume());
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(lastStart()?.resumeId).toBe("fake-past-0001");
  expect(h.fills).not.toHaveBeenCalled();
});

test("a_transcript_session_mounts_the_line: resume and fill", async () => {
  await openPast();
  await waitFor(() => expect(h.lines.length).toBeGreaterThan(0));
  const props = h.lines.at(-1) as { onResumeAndFill: (text?: string) => void };
  await act(async () => props.onResumeAndFill(FILL));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(lastStart()?.resumeId).toBe("fake-past-0001");
  await waitFor(() =>
    expect(h.fills).toHaveBeenCalledWith("a:claude-code|/fake/dir|fake-past-0001", FILL),
  );
});

test("composer_gets_the_draft_key", async () => {
  await openPast();
  fireEvent.click(await screen.findByRole("button", { name: "Continue in chat" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(h.draftKeys).toContain("a:claude-code|/fake/dir|fake-past-0001"));
  expect(h.draftKeys, "a live key is never a draft key").not.toContain("key-new");
});
