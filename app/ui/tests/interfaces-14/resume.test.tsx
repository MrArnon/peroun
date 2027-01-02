import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { install13, pastRow } from "../interfaces-13/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

const h = vi.hoisted(() => ({ lines: [] as Record<string, unknown>[] }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/InterruptedLine", async () => {
  const { createElement } = await import("react");
  const InterruptedLine = (props: Record<string, unknown>) => {
    h.lines.push(props);
    return createElement("p", { "data-slot": "InterruptedLine" }, "Fake interrupted line");
  };
  return { InterruptedLine, default: InterruptedLine };
});

await import("../../src/api");

const FILL = "Continue where you stopped.";

beforeEach(() => {
  resetApi();
  install13();
  h.lines.length = 0;
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Element.prototype.scrollIntoView = vi.fn();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

type LineProps = {
  onResume: () => unknown;
  onResumeAndFill: (text: string) => unknown;
};

const openPast = async () => {
  mocks.listSessions.mockResolvedValue([pastRow()]);
  const { default: App } = (await import("../../src/App")) as { default: ComponentType };
  render(<App />);
  fireEvent.click(await screen.findByRole("option", { name: "Fake past work" }));
  await waitFor(() => expect(h.lines.length).toBeGreaterThan(0));
  return h.lines.at(-1) as unknown as LineProps;
};

// A start the test settles by hand.
const heldStart = () => {
  let settle: (key: string) => void = () => {};
  const held = new Promise<string>((done) => {
    settle = done;
  });
  mocks.agentStart = vi.fn(() => held);
  return (key: string) => settle(key);
};

const isThenable = (value: unknown): value is Promise<unknown> =>
  typeof (value as { then?: unknown } | null)?.then === "function";

const follows = async (run: () => unknown) => {
  const settle = heldStart();
  let answer: unknown;
  await act(async () => {
    answer = run();
  });
  expect(isThenable(answer), "the handler answers a promise").toBe(true);
  let done = false;
  void (answer as Promise<unknown>).then(() => {
    done = true;
  });
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  await act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });
  expect(done, "it waits for the start").toBe(false);
  await act(async () => {
    settle("key-new");
    await answer;
  });
  expect(done, "it ends with the start").toBe(true);
};

test("a_resume_promise_reaches_the_line", async () => {
  const props = await openPast();
  await follows(() => props.onResume());
  expect(
    (mocks.agentStart.mock.calls[0]?.[0] as Record<string, unknown> | undefined)?.resumeId,
  ).toBe("fake-past-0001");
});

test("a_resume_promise_reaches_the_line: resume and fill", async () => {
  const props = await openPast();
  await follows(() => props.onResumeAndFill(FILL));
  expect(
    (mocks.agentStart.mock.calls[0]?.[0] as Record<string, unknown> | undefined)?.resumeId,
  ).toBe("fake-past-0001");
});
