import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { agentKey, listed, ref, seed, stored } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const MARK = "Unsent draft";
const FORGET = "Forget unsent drafts";
const FORGOTTEN = "Unsent drafts forgotten";
const A = ref("fake-marked-a");
const B = ref("fake-marked-b");
const GONE = ref("fake-gone-from-list");

async function modules() {
  const { SessionSidebar } = await import("../../src/SessionSidebar");
  const { DraftMark } = await import("../../src/workspace/draftMarks");
  const drafts = await import("../../src/chat/drafts");
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const SettingsView = mod.SettingsView ?? mod.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  return { SessionSidebar, DraftMark, drafts, SettingsView };
}

const option = (title: string) => screen.findByRole("option", { name: new RegExp(title) });

beforeEach(async () => {
  vi.resetModules();
  localStorage.clear();
  sessionStorage.clear();
  localStorage.setItem("peroun.settingsFolded", "[]");
  await import("../../src/api");
  resetApi();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
  sessionStorage.clear();
});

test("the_row_describes_its_draft", async () => {
  seed({ [agentKey(A)]: { text: "a fake unsent draft" } });
  listed([A, B]);
  const { SessionSidebar, DraftMark } = await modules();

  render(
    <>
      <DraftMark draftKey={agentKey(A)} id="fake-mark-a" />
      <button type="button" aria-describedby="fake-mark-a">
        Fake row a
      </button>
      <DraftMark draftKey={agentKey(B)} id="fake-mark-b" />
      <button type="button" aria-describedby="fake-mark-b">
        Fake row b
      </button>
    </>,
  );
  expect(screen.getByRole("button", { name: "Fake row a" })).toHaveAccessibleDescription(
    new RegExp(MARK),
  );
  expect(screen.getByRole("button", { name: "Fake row b" })).not.toHaveAccessibleDescription(
    new RegExp(MARK),
  );
  cleanup();

  render(<SessionSidebar onSelect={() => {}} />);
  await waitFor(() => expect(mocks.listSessions).toHaveBeenCalled());
  await waitFor(async () =>
    expect(await option("Fake session 1")).toHaveAccessibleDescription(new RegExp(MARK)),
  );
  expect(await option("Fake session 2")).not.toHaveAccessibleDescription(new RegExp(MARK));
});

test("a_session_gone_from_the_list_drops_it", async () => {
  seed({
    [agentKey(A)]: { text: "still listed" },
    [agentKey(GONE)]: { text: "its session is gone" },
  });
  listed([A, B]);
  const { SessionSidebar, drafts } = await modules();

  render(<SessionSidebar onSelect={() => {}} />);
  await waitFor(async () =>
    expect(await option("Fake session 1")).toHaveAccessibleDescription(new RegExp(MARK)),
  );
  await waitFor(() => expect(drafts.hasDraft(agentKey(GONE))).toBe(false));
  expect(drafts.hasDraft(agentKey(A))).toBe(true);
});

test("forget_clears_all_and_the_marks", async () => {
  seed({
    [agentKey(A)]: { text: "first fake draft" },
    [agentKey(B)]: { text: "second fake draft" },
  });
  listed([A, B]);
  const { SessionSidebar, SettingsView, drafts } = await modules();

  render(
    <>
      <SessionSidebar onSelect={() => {}} />
      <SettingsView />
    </>,
  );
  await waitFor(async () => {
    expect(await option("Fake session 1")).toHaveAccessibleDescription(new RegExp(MARK));
    expect(await option("Fake session 2")).toHaveAccessibleDescription(new RegExp(MARK));
  });

  act(() => {
    fireEvent.click(screen.getByRole("button", { name: FORGET }));
  });
  await waitFor(() =>
    expect(
      screen.getAllByRole("status").some((s) => (s.textContent ?? "").includes(FORGOTTEN)),
    ).toBe(true),
  );
  await waitFor(async () => {
    expect(await option("Fake session 1")).not.toHaveAccessibleDescription(new RegExp(MARK));
    expect(await option("Fake session 2")).not.toHaveAccessibleDescription(new RegExp(MARK));
  });
  expect(drafts.hasDraft(agentKey(A))).toBe(false);
  expect(drafts.hasDraft(agentKey(B))).toBe(false);
  expect(Object.keys(stored())).toHaveLength(0);
});
