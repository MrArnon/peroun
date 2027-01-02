import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { install13, pastRow } from "../interfaces-13/helpers";
import { FILL, QUIT_LINE, record } from "../p13-interrupted/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const SID = "fake-past-0001";
const FOLDER = "/fake/dir";
const DRAFT = "my kept fake words";

beforeEach(() => {
  resetApi();
  install13();
  localStorage.clear();
  localStorage.setItem(
    "peroun.drafts",
    JSON.stringify({
      [`a:claude-code|${FOLDER}|${SID}`]: {
        text: DRAFT,
        at: Date.now() - 60_000,
        attachments: false,
      },
    }),
  );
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

test("an_interrupted_tab_with_a_draft", async () => {
  const { default: App } = (await import("../../src/App")) as { default: ComponentType };
  render(<App />);
  const option = await screen.findByRole("option", { name: "Fake past work" });
  await waitFor(() => expect(option).toHaveAccessibleDescription(/Interrupted/));
  expect(option).toHaveAccessibleDescription(/Unsent draft/);

  fireEvent.click(option);
  await screen.findByText(QUIT_LINE);
  fireEvent.click(screen.getByRole("button", { name: "Resume and continue" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(mocks.agentStart.mock.calls[0][0]).toMatchObject({ resumeId: SID });

  const box = (await screen.findByRole("textbox", { name: "Message" })) as HTMLTextAreaElement;
  await waitFor(() => expect(box.value).toBe(DRAFT));
  await new Promise((r) => setTimeout(r, 200));
  expect(box.value, "the fill adds nothing to a draft").toBe(DRAFT);
  expect(box.value).not.toContain(FILL);
  expect(mocks.agentPrompt).not.toHaveBeenCalled();
  expect(screen.queryByText(QUIT_LINE)).toBeNull();
});
