import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { type ComponentType, useRef, useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { install13, pastRow } from "../interfaces-13/helpers";
import { FILL, QUIT_LINE, record } from "../p13-interrupted/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");
const drafts = await import("../../src/chat/drafts");

vi.setConfig({ testTimeout: 20_000 });

const SID = "fake-past-0001";
const FOLDER = "/fake/dir";

beforeEach(() => {
  resetApi();
  install13();
  localStorage.clear();
  mocks.listSessions.mockResolvedValue([pastRow()]);
  mocks.interruptedList = vi
    .fn()
    .mockResolvedValue([record({ agentId: "claude-code", folder: FOLDER, agentSessionId: SID })]);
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

test("an_interrupted_tab_without_a_draft_is_filled", async () => {
  const { default: App } = (await import("../../src/App")) as { default: ComponentType };
  render(<App />);
  const option = await screen.findByRole("option", { name: "Fake past work" });
  await waitFor(() => expect(option).toHaveAccessibleDescription(/Interrupted/));

  fireEvent.click(option);
  await screen.findByText(QUIT_LINE);
  fireEvent.click(screen.getByRole("button", { name: "Resume and continue" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(mocks.agentStart.mock.calls[0][0]).toMatchObject({ resumeId: SID });

  const box = (await screen.findByRole("textbox", { name: "Message" })) as HTMLTextAreaElement;
  await waitFor(() => expect(box.value).toBe(FILL));
  await waitFor(() => expect(box).toHaveFocus());
  expect([box.selectionStart, box.selectionEnd], "the fill is selected").toEqual([0, FILL.length]);
  expect(mocks.agentPrompt).not.toHaveBeenCalled();
});

const KEY = `a:claude-code|${FOLDER}|${SID}`;

function FakeBox() {
  const { useDraft } = drafts;
  const [v, setV] = useState("");
  const el = useRef<HTMLTextAreaElement>(null);
  useDraft("fake-box", KEY, v, setV, false, false, el);
  return (
    <textarea ref={el} aria-label="Fake box" value={v} onChange={(e) => setV(e.target.value)} />
  );
}

const selected = async () => {
  const box = screen.getByRole("textbox", { name: "Fake box" }) as HTMLTextAreaElement;
  await waitFor(() => expect(box.value).toBe(FILL));
  expect(box).toHaveFocus();
  expect([box.selectionStart, box.selectionEnd]).toEqual([0, FILL.length]);
};

test("a_fill_into_a_shown_box_is_selected", async () => {
  render(<FakeBox />);
  act(() => drafts.fillUnlessDraft(KEY, FILL));
  await selected();
});

test("a_fill_before_the_box_shows_is_selected_when_it_shows", async () => {
  drafts.fillUnlessDraft(KEY, FILL);
  render(<FakeBox />);
  await selected();
});
