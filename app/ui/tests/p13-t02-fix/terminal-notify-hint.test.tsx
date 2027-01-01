import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MAIN_SWITCH, resetFakes } from "../p10-terminal-notify/helpers";
import { installMatchMedia } from "../theme/harness";
import { resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/agentsApi", async (original) =>
  (await import("../p10-terminal-notify/helpers")).agentsApiMock(original),
);
vi.mock("@tauri-apps/api/event", async () =>
  (await import("../p10-terminal-notify/helpers")).eventMock(),
);

const { TerminalNotifySettings } = await import("../../src/workspace/TerminalNotifySettings");

beforeEach(() => {
  resetApi();
  resetFakes();
  installMatchMedia(false);
});

afterEach(() => cleanup());

test("the_hint_counts_the_three_hook_entries", async () => {
  render(<TerminalNotifySettings />);
  const main = await screen.findByRole("checkbox", { name: MAIN_SWITCH });
  expect(main).toHaveAccessibleDescription(/^Adds three entries to the agent's settings\./);
});
