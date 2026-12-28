import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { lastModels, rememberModels } from "../../src/chat/modelCache";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

type Rows = Parameters<typeof rememberModels>[1];

const list = (...names: string[]) =>
  names.map((n) => ({
    value: `fake-${n.toLowerCase()}`,
    displayName: `Fake ${n}`,
    description: "",
    effortLevels: ["low"],
  })) as unknown as Rows;

const first = list("Alpha", "Beta");
const second = list("Gamma");
const fromAgent = list("Delta", "Epsilon");

const push = (sessionKey: string, event: Record<string, unknown>, seq: number) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string }, ...{ seq } });
  });

const shownModels = async () => {
  fireEvent.click(await screen.findByRole("button", { name: /^Model/ }));
  const names = screen.getAllByRole("menuitemradio").map((i) => i.textContent?.trim());
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  return names;
};

const openWith = async (key: string, profileId: string) => {
  mocks.agentList.mockResolvedValue([{ ...live(key, "/work/alpha", "starting"), profileId }]);
  // A layout saved by an earlier mount would keep the new session's tab in the background.
  localStorage.removeItem("peroun.workspace.layout");
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
};

beforeEach(() => {
  localStorage.clear();
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("last_known_models_are_kept_per_agent_and_profile", async () => {
  rememberModels("default:fake-p1", first);
  rememberModels("default:fake-p2", second);

  await openWith("k1", "fake-p1");
  expect(await shownModels()).toEqual(["Fake Alpha", "Fake Beta"]);
  cleanup();

  await openWith("k2", "fake-p2");
  expect(await shownModels()).toEqual(["Fake Gamma"]);

  push("k2", { kind: "models", models: fromAgent, current: "fake-delta", effort: null }, 1);
  expect(await shownModels()).toEqual(["Fake Delta", "Fake Epsilon"]);
  const pill = screen.getByRole("button", { name: /^Model/ });
  expect(pill.getAttribute("title") ?? "").not.toContain("last known list");
  expect(lastModels("default:fake-p2")).toEqual(fromAgent);
  expect(lastModels("default:fake-p1")).toEqual(first);
});
