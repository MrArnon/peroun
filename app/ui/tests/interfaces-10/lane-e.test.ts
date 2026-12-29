import { expect, test, vi } from "vitest";
import { terminalTargetsNow } from "../../src/terminalTargets";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

test("release_terminal_stub_does_nothing", async () => {
  const { releaseTerminal } = await import("../../src/TerminalTab");
  expect(releaseTerminal("pty-fake-1")).toBeUndefined();
  expect(releaseTerminal("pty-fake-unknown")).toBeUndefined();
  expect(terminalTargetsNow(), "no terminal registers until its lane").toEqual([]);
});
