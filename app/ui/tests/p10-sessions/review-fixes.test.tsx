import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SessionSidebar } from "../../src/SessionSidebar";
import { LiveSessions } from "../../src/workspace/LiveSessions";
import { mocks } from "../workspace/helpers";
import {
  clearMarks,
  expandOtherFolders,
  hideAll,
  hideRow,
  OTHER_FOLDERS,
  option,
  ROWS,
  STATES,
  showHiddenButton,
} from "./fixtures";

const seen = vi.hoisted(() => ({
  calls: [] as string[],
  invokes: [] as string[],
  sessionFoldersState: vi.fn(),
}));

vi.mock("../../src/api", async () => {
  const helpers = await import("../workspace/helpers");
  helpers.createApiMock();
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => {
          seen.calls.push(name);
          return helpers.mocks[name]?.(...args);
        };
      },
      has: (_t, name: string) => name in helpers.mocks,
    },
  );
});
vi.mock("../../src/workspace/sessionFoldersApi", () => ({
  sessionFoldersState: (...args: unknown[]) => {
    seen.calls.push("sessionFoldersState");
    return seen.sessionFoldersState(...args);
  },
}));
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  invoke: (cmd: string) => {
    seen.invokes.push(cmd);
    return new Promise(() => {});
  },
}));

const renderSidebar = async () => {
  render(<SessionSidebar />);
  await screen.findByRole("option", { name: /Alpha work/ });
  await screen.findByRole("button", { name: OTHER_FOLDERS });
};

beforeEach(() => {
  localStorage.clear();
  clearMarks();
  mocks.listSessions.mockResolvedValue(ROWS);
  mocks.searchSessions.mockResolvedValue([]);
  seen.sessionFoldersState.mockReset();
  seen.sessionFoldersState.mockResolvedValue(STATES);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMarks();
  localStorage.clear();
});

test("other_folders_rows_describe_their_folder", async () => {
  await renderSidebar();
  await expandOtherFolders();
  const row = option("Scratch run");
  const ids = (row.getAttribute("aria-describedby") ?? "").split(" ");
  const folder = ids.map((id) => document.getElementById(id)).find((el) => el?.title);
  expect(folder).toHaveTextContent("fake-scratch");
  expect(folder).toHaveAttribute("title", "/tmp/fake-scratch");
});

test("focus_moves_on_after_hide_all_and_show", async () => {
  await renderSidebar();
  await hideAll();
  const toggle = await waitFor(() => {
    const b = showHiddenButton();
    if (!b) throw new Error("no hidden sessions button");
    return b;
  });
  await waitFor(() => expect(toggle).toHaveFocus());
  fireEvent.click(toggle);
  const shows = await screen.findAllByRole("button", { name: /^Show in the list/ });
  fireEvent.click(shows[0]);
  await waitFor(() =>
    expect(document.activeElement).toBe(
      screen.getAllByRole("button", { name: /^Show in the list/ })[0],
    ),
  );
  expect(screen.getAllByRole("button", { name: /^Show in the list/ })).toHaveLength(
    shows.length - 1,
  );
});

test("showing_the_last_hidden_session_returns_focus_to_the_list", async () => {
  await renderSidebar();
  await hideRow("Alpha work");
  const toggle = await waitFor(() => {
    const b = showHiddenButton();
    if (!b) throw new Error("no hidden sessions button");
    return b;
  });
  fireEvent.click(toggle);
  fireEvent.click(await screen.findByRole("button", { name: /^Show in the list/ }));
  await waitFor(() => expect(showHiddenButton()).toBeFalsy());
  await waitFor(() => expect(document.activeElement).toHaveAttribute("role", "option"));
  expect(document.activeElement).toHaveAttribute("tabindex", "0");

  await hideRow("Alpha older");
  await waitFor(() => expect(showHiddenButton()).toBeTruthy());
  expect(document.activeElement).not.toBe(showHiddenButton());
});

test("hide_is_offered_only_in_the_history_list", async () => {
  const noop = () => {};
  const live = render(
    <LiveSessions
      sessions={[
        {
          key: "k1",
          cwd: "/work/alpha",
          resumeId: null,
          agentSessionId: "a1",
          profileId: null,
          state: "ready",
        },
      ]}
      attention={{}}
      onOpen={noop}
      onDismiss={noop}
      onClearClosed={noop}
    />,
  );
  await renderSidebar();
  const items = async (target: HTMLElement) => {
    fireEvent.contextMenu(target, { clientX: 40, clientY: 60 });
    const menu = await screen.findByRole("menu");
    const names = within(menu)
      .getAllByRole("menuitem")
      .map((m) => m.textContent);
    fireEvent.keyDown(menu, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
    return names;
  };
  const liveRow = within(live.container).getByRole("button", { name: /—/ });
  expect(await items(liveRow)).not.toContain("Hide from the list");
  expect(await items(option("Alpha work"))).toContain("Hide from the list");
});
