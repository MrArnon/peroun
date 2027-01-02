import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { useActivityReport } from "../../src/workspace/activityReport";
import { setContinues } from "../../src/workspace/continuesList";
import { initialWorkspace } from "../../src/workspace/store";
import { mocks, resetApi } from "../workspace/helpers";
import { installPowerMocks } from "./power";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const state = initialWorkspace();
let renders = 0;

function Host() {
  renders += 1;
  useActivityReport(state, (key) => `Fake ${key}`);
  return null;
}

const stored = (key: string | null) =>
  act(() => {
    dispatchEvent(new StorageEvent("storage", { key }));
  });

beforeEach(() => {
  resetApi();
  installPowerMocks();
  setContinues([]);
  localStorage.clear();
  renders = 0;
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

const loaded = () =>
  act(async () => {
    await import("../../src/workspace/awakeReport");
    await new Promise((resolve) => setTimeout(resolve, 0));
  });

test("other_keys_from_other_windows_do_not_rerender", async () => {
  render(<Host />);
  await loaded();
  const before = renders;
  stored("peroun.fakeDraft");
  stored("peroun.fakeLayout");
  expect(renders).toBe(before);
  stored("peroun.keepAwake");
  expect(renders).toBe(before + 1);
  stored(null);
  expect(renders).toBe(before + 2);
});

test("a_switch_from_another_window_is_reported", async () => {
  render(<Host />);
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 400));
  });
  localStorage.setItem("peroun.quitGuard", "0");
  stored("peroun.quitGuard");
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 400));
  });
  const calls = mocks.activityReport?.mock.calls ?? [];
  expect(calls.at(-1)?.[0]).toMatchObject({ quitGuard: false });
});
