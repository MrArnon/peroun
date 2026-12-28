import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const pastSession = {
  id: "fake-past-1",
  parentId: null,
  title: "Fake past work",
  cwd: "/fake/alpha",
  gitBranch: null,
  updatedMs: 100,
  userMessages: 1,
  childCount: 0,
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.knownRepos.mockResolvedValue(["/fake/alpha"]);
  mocks.listSessions.mockResolvedValue([pastSession]);
  mocks.getTranscript.mockResolvedValue([{ kind: "user", text: "fake question", ts: 1 }]);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("transcript_buttons_use_the_app_style", async () => {
  const App = (await import("../../src/App")).default;
  render(<App />);
  fireEvent.click(await screen.findByRole("option", { name: "Fake past work" }));
  for (const name of ["Open in terminal", "Continue in chat"]) {
    const button = await screen.findByRole("button", { name });
    expect(button, name).toHaveClass("toolbar-button");
  }
});
