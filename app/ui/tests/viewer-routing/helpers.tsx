import { act, render, screen, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import { listeners, live, mocks } from "../workspace/helpers";

export const LAYOUT_KEY = "peroun.workspace.layout";
export const LINKS_KEY = "peroun.viewer.openLinks";

type SlotProps = {
  path: string;
  line: number | null;
  mode: string;
  cwd: string | null;
  visible: boolean;
  epoch: number;
};

export const viewerSlotMock = async () => {
  const { createElement } = await import("react");
  return {
    ViewerSlot: (p: SlotProps) =>
      createElement(
        "div",
        {
          "data-testid": "fake-viewer-slot",
          "data-path": p.path,
          "data-line": p.line === null ? "none" : String(p.line),
          "data-mode": p.mode,
          "data-cwd": p.cwd ?? "none",
          "data-visible": String(p.visible),
          "data-epoch": String(p.epoch),
        },
        `Fake viewer for ${p.path}`,
      ),
  };
};

export const touchedMock = () => ({
  touchedFiles: vi.fn((_items: unknown, _cwd: string) => ({
    inside: ["/r/a.ts"],
    outside: [] as string[],
  })),
});

export const fakeFile = (path: string, over: Partial<ViewerFile> = {}): ViewerFile => ({
  id: "fake-id-0",
  path,
  name: path.slice(path.lastIndexOf("/") + 1),
  kind: "code",
  bytes: 12,
  modifiedMs: 1000,
  mediaType: null,
  language: "ts",
  tooLarge: false,
  repo: null,
  relative: null,
  quickLook: false,
  ...over,
});

const LINKABLE = new Set(["src/beta.ts", "link/a.ts", "a.ts"]);

const resolveFake = (cwd: string, raw: string) => {
  const path = raw.replace(/:\d+(?::\d+)?$/, "");
  if (!LINKABLE.has(path)) return null;
  return `${cwd}/${path}`;
};

let probes = 0;

export const resetViewerApi = (aliases: Record<string, string> = {}) => {
  probes = 0;
  mocks.viewerOpen = vi.fn((path: string) => {
    probes += 1;
    return Promise.resolve(fakeFile(aliases[path] ?? path, { id: `fake-probe-${probes}` }));
  });
  mocks.viewerPick = vi.fn().mockResolvedValue(null);
  mocks.viewerClose = vi.fn().mockResolvedValue(undefined);
  mocks.viewerOpenDefault = vi.fn().mockResolvedValue(undefined);
  mocks.openPath = vi.fn().mockResolvedValue(undefined);
  mocks.revealPath = vi.fn().mockResolvedValue(undefined);
  mocks.resolvePath = vi.fn((cwd: string, path: string) => Promise.resolve(resolveFake(cwd, path)));
  mocks.gitChanges = vi.fn().mockResolvedValue({
    repo: true,
    files: [
      {
        path: "a.ts",
        oldPath: null,
        status: "modified",
        additions: 1,
        deletions: 1,
        binary: false,
      },
    ],
    ignored: [],
    truncated: false,
  });
  mocks.gitFileDiff = vi.fn((_cwd: string, path: string) =>
    Promise.resolve({ path, status: "modified", binary: false, tooLarge: false, hunks: [] }),
  );
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
};

export const usePlatform = (mac: boolean) => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue(mac ? "MacIntel" : "Win32");
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(
    mac ? "Mozilla/5.0 (Macintosh; Fake)" : "Mozilla/5.0 (Windows NT 10.0; Fake)",
  );
};

type PaneSeed = { tabs: string[]; active: string };

export const seed = async (panes: PaneSeed[], focus: number, sessions: [string, string][]) => {
  localStorage.setItem(LAYOUT_KEY, JSON.stringify({ panes, focus }));
  mocks.agentList.mockResolvedValue(sessions.map(([key, cwd]) => live(key, cwd, "ready")));
  const App = (await import("../../src/App")).default;
  render(<App />);
  const regions: HTMLElement[] = [];
  for (const [i, p] of panes.entries()) {
    const region = await screen.findByRole("region", { name: `Pane ${i + 1}` });
    await waitFor(() => expect(within(region).getAllByRole("tab")).toHaveLength(p.tabs.length));
    regions.push(region);
  }
  return regions;
};

export const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string } });
  });

let said = 0;

export const say = (sessionKey: string, text: string) => {
  said += 1;
  return push(sessionKey, {
    kind: "assistantMessage",
    messageId: `fake-m-${said}`,
    blocks: [{ type: "text", text }],
  });
};

export const turnEnd = (sessionKey: string) =>
  push(sessionKey, { kind: "turnEnd", isError: false, durationMs: 5 });

export const settle = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 60));
  });

export const tabs = (pane: HTMLElement) => within(pane).getAllByRole("tab");

export const tabTexts = (pane: HTMLElement) => tabs(pane).map((t) => t.textContent ?? "");

export const allTabsNamed = (name: RegExp) =>
  screen.queryAllByRole("tab").filter((t) => name.test(t.textContent ?? ""));

export const slots = (path: string) =>
  screen.queryAllByTestId("fake-viewer-slot").filter((s) => s.dataset.path === path);

export const shownSlot = async (path: string) => {
  let found: HTMLElement | undefined;
  await waitFor(() => {
    found = slots(path).find((s) => s.dataset.visible === "true");
    expect(found).toBeDefined();
  });
  return found as HTMLElement;
};

export const findLink = (pane: HTMLElement, name: string) =>
  within(pane).findByRole("link", { name }, { timeout: 3000 });
