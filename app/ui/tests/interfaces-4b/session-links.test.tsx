import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ChatStore } from "../../src/chat/sessionStore";
import type { OpenFile, ReviewSession, SessionLinks } from "../../src/viewer/openFile";
import { installMatchMedia, tauri } from "../theme/harness";
import {
  fakeFile,
  findLink,
  push,
  resetViewerApi,
  say,
  seed,
  settle,
  shownSlot,
  tabs,
  turnEnd,
  usePlatform,
} from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";

const captured = vi.hoisted(() => ({
  links: new Map<string, unknown>(),
  cwd: new Map<string, string | null>(),
  stores: [] as unknown[],
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/chat/sessionStore", async (importOriginal) => {
  const real = await importOriginal<typeof import("../../src/chat/sessionStore")>();
  return {
    ...real,
    createChatStore: () => {
      const store = real.createChatStore();
      captured.stores.push(store);
      return store;
    },
  };
});
vi.mock("../../src/viewer/ViewerSlot", async () => {
  const { createElement, useContext } = await import("react");
  const { SessionLinksContext } = await import("../../src/viewer/openFile");
  const ViewerSlot = (p: { path: string; cwd: string | null; visible: boolean }) => {
    captured.links.set(p.path, useContext(SessionLinksContext));
    captured.cwd.set(p.path, p.cwd);
    return createElement(
      "div",
      { "data-testid": "fake-viewer-slot", "data-path": p.path, "data-visible": String(p.visible) },
      `Fake viewer for ${p.path}`,
    );
  };
  return { ViewerSlot, default: ViewerSlot };
});

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

beforeEach(() => {
  resetApi();
  resetViewerApi();
  captured.links.clear();
  captured.cwd.clear();
  captured.stores.length = 0;
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  usePlatform(true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const linksOf = (path: string): SessionLinks => {
  const links = captured.links.get(path) as SessionLinks | null | undefined;
  if (!links) throw new Error(`no session links for ${path}`);
  return links;
};

const draftOf = (key: string): string[] =>
  (captured.stores as ChatStore[]).map((s) => s.draft(key)).filter((d) => d !== "");

const commandO = () =>
  act(() => {
    fireEvent.keyDown(document.body, { key: "o", code: "KeyO", metaKey: true });
  });

const openPicked = async (path: string, id: string) => {
  mocks.viewerPick.mockResolvedValue(fakeFile(path, { id }));
  await commandO();
  await shownSlot(path);
};

const tabNamed = (name: RegExp) =>
  screen.queryAllByRole("tab").filter((t) => name.test(t.textContent ?? ""));

const selected = (name: RegExp) => {
  const found = tabNamed(name);
  expect(found, `one tab named ${name}`).toHaveLength(1);
  return found[0]?.getAttribute("aria-selected") === "true";
};

const messageBoxFocused = (text: string) => {
  const boxes = screen.getAllByRole("textbox", { name: "Message" }) as HTMLTextAreaElement[];
  const active = boxes.find((b) => b === document.activeElement);
  expect(active, "a message box has the focus").toBeDefined();
  expect(active?.value).toBe(text);
};

const PICKED = "/work/files/notes.ts";

test("send_to_session_appends_and_focuses", async () => {
  await seed(
    [
      { tabs: ["chat:k1", "chat:k3"], active: "chat:k1" },
      { tabs: ["chat:k2"], active: "chat:k2" },
    ],
    1,
    [
      ["k1", "/work/alpha"],
      ["k2", "/work/beta"],
      ["k3", "/work/gamma"],
    ],
  );
  await openPicked(PICKED, "fake-pick-1");
  expect(selected(/beta/)).toBe(false);

  await act(async () => linksOf(PICKED).sendToSession("k2", "fake review one"));
  await waitFor(() => expect(draftOf("k2")).toContain("fake review one"));
  await waitFor(() => expect(selected(/beta/)).toBe(true));
  await waitFor(() => messageBoxFocused("fake review one"));

  await act(async () => linksOf(PICKED).sendToSession("k2", "fake review two"));
  const both = "fake review one\n\nfake review two";
  await waitFor(() => expect(draftOf("k2")).toContain(both));
  await waitFor(() => messageBoxFocused(both));

  expect(selected(/gamma/)).toBe(false);
  await act(async () => linksOf(PICKED).sendToSession("k3", "fake review three"));
  await waitFor(() => expect(selected(/gamma/)).toBe(true));
  await waitFor(() => expect(draftOf("k3")).toContain("fake review three"));
  await waitFor(() => messageBoxFocused("fake review three"));
  expect(draftOf("k1")).toEqual([]);

  await settle();
  expect(mocks.agentPrompt).not.toHaveBeenCalled();
  for (const name of Object.keys(mocks)) {
    if (/^agent(Send|Prompt)/.test(name)) expect(mocks[name], name).not.toHaveBeenCalled();
  }
});

const activity = async (key: string) => {
  push(key, { kind: "userPrompt", text: `fake prompt for ${key}` });
  say(key, `fake answer from ${key}`);
  turnEnd(key);
  await act(async () => {
    await new Promise((r) => setTimeout(r, 40));
  });
};

test("review_sessions_list_folder_sessions_first", async () => {
  const [pane] = await seed(
    [
      {
        tabs: ["chat:k1", "chat:k2", "chat:k3", "chat:k4", "chat:k5", "chat:k6"],
        active: "chat:k1",
      },
    ],
    0,
    [
      ["k1", "/r"],
      ["k2", "/r/src"],
      ["k3", "/r/src"],
      ["k4", "/s"],
      ["k5", "/r/sr"],
      ["k6", "/r/src/deeper"],
    ],
  );
  say("k1", "Look at src/beta.ts:42 for the fake bug.");
  await findLink(pane, "src/beta.ts:42");
  await act(async () => {
    await new Promise((r) => setTimeout(r, 40));
  });
  await activity("k2");
  await activity("k3");

  fireEvent.click(tabs(pane)[0] as HTMLElement);
  const links = await within(pane).findAllByRole("link", { name: "src/beta.ts:42" });
  fireEvent.click(links[0] as HTMLElement);
  const path = "/r/src/beta.ts";
  await shownSlot(path);
  expect(captured.cwd.get(path)).toBe("/r");

  const listed: ReviewSession[] = linksOf(path).reviewSessions(path);
  expect(listed.map((s) => s.key)).toEqual(["k1", "k3", "k2"]);
  expect(listed.map((s) => s.cwd)).toEqual(["/r", "/r/src", "/r/src"]);
  for (const s of listed) {
    expect(typeof s.title, s.key).toBe("string");
    expect(typeof s.agentName, s.key).toBe("string");
  }
  expect(linksOf(path).reviewSessions("/elsewhere/fake.ts")).toEqual([]);
});

test("session_links_are_provided_per_tab", async () => {
  const opener: OpenFile = vi.fn();
  expect(typeof opener).toBe("function");
  await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/work/alpha"]]);
  await openPicked("/work/alpha/one.ts", "fake-pick-1");
  await openPicked("/work/alpha/two.ts", "fake-pick-2");
  for (const path of ["/work/alpha/one.ts", "/work/alpha/two.ts"]) {
    const links = linksOf(path);
    expect(typeof links.sendToSession, path).toBe("function");
    expect(typeof links.reviewSessions, path).toBe("function");
    expect(
      links.reviewSessions(path).map((s) => s.key),
      path,
    ).toEqual(["k1"]);
  }
});
