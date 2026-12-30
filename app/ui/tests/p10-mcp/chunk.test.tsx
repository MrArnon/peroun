import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { ready, renderApp } from "./app";
import { readyRows } from "./harness";

// Alone in its file: the asker's module is evaluated once per file.
const h = vi.hoisted(() => ({ imports: 0, starts: 0 }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/shell/helpers")).createExtApiMock(),
);
vi.mock("../../src/workspace/mcpRecheck", () => {
  h.imports += 1;
  return {
    startRecheck: () => {
      h.starts += 1;
      return { recheckAll: () => {}, stop: () => {} };
    },
  };
});

beforeEach(() => {
  resetApi();
  mocks.agentMcpStatus = vi.fn(() => new Promise(() => {}));
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

test("the_recheck_chunk_loads_with_the_first_problem", async () => {
  await renderApp();
  ready("k1", "/work/alpha", [{ name: "notes-server", status: "connected" }]);
  await pause(300);
  expect(h.imports).toBe(0);
  expect(h.starts).toBe(0);

  ready("k2", "/work/beta", readyRows("A"));
  await vi.waitFor(() => expect(h.starts).toBe(1));
  expect(h.imports).toBe(1);

  ready("k1", "/work/alpha", [{ name: "docs-server", status: "needs-auth" }]);
  await pause(300);
  expect(h.imports).toBe(1);
  expect(h.starts).toBe(1);
});
