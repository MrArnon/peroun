import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { ProfileForm } from "../../src/profiles/ProfileForm";
import { ProfilesPanel } from "../../src/profiles/ProfilesPanel";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const PRODUCT = /Claude|Opus|Sonnet|Haiku/;
const PROVIDER = /Anthropic|Amazon|Bedrock|Google|Vertex|AWS|Azure|Claude|Opus|Sonnet|Haiku/;

const matching = (root: Element, pattern: RegExp): string[] => {
  const found: string[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.textContent ?? "";
    if (pattern.test(text)) found.push(text);
  }
  for (const el of [root, ...Array.from(root.querySelectorAll("*"))]) {
    for (const attr of ["title", "aria-label", "placeholder"]) {
      const value = el.getAttribute(attr);
      if (value && pattern.test(value)) found.push(`${attr}=${value}`);
    }
  }
  return found;
};

const inherit = {
  id: "inherit",
  name: "Use my settings",
  kind: { type: "inherit" as const },
  models: null,
  hasSecret: false,
};

const gateway = {
  id: "g1",
  name: "Work gateway",
  kind: { type: "gateway" as const, baseUrl: "https://gateway.example.test" },
  models: null,
  hasSecret: true,
};

const keyed = {
  id: "k1",
  name: "Key one",
  kind: { type: "anthropicApiKey" as const },
  models: null,
  hasSecret: true,
};

const cloudA = {
  id: "c1",
  name: "Cloud one",
  kind: { type: "bedrock" as const, region: "region-test-1", awsProfile: "profile-test" },
  models: null,
  hasSecret: false,
};

const cloudB = {
  id: "c2",
  name: "Cloud two",
  kind: { type: "vertex" as const, projectId: "project-test", region: "region-test-2" },
  models: null,
  hasSecret: false,
};

let seq = 0;
const push = (event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey: "k1", event: event as never, ...{ seq } });
  });

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.knownRepos.mockResolvedValue(["/work/alpha"]);
  mocks.profilesList.mockResolvedValue([inherit, gateway]);
  mocks.profileSave = vi.fn().mockResolvedValue(undefined);
  mocks.profileDelete = vi.fn().mockResolvedValue(undefined);
  mocks.agentSetModel = vi.fn().mockResolvedValue(undefined);
  mocks.agentSetEffort = vi.fn().mockResolvedValue(undefined);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("ui_text_names_no_product", async () => {
  const App = (await import("../../src/App")).default;
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/alpha" });
  expect(within(dialog).getByRole("combobox", { name: "Permission mode" })).toBeInTheDocument();
  expect((dialog.textContent ?? "").replace(/\s+/g, " ")).toContain(
    "What the agent may do without asking. Use my settings keeps the mode from your agent's own settings.",
  );
  expect(matching(dialog, PRODUCT)).toEqual([]);
  cleanup();

  const panel = render(<ProfilesPanel />);
  fireEvent.click(await screen.findByRole("button", { name: "Use my settings" }));
  await waitFor(() =>
    expect(panel.container.textContent ?? "").toContain("Uses your agent's own settings."),
  );
  expect(matching(panel.container, PRODUCT)).toEqual([]);
  cleanup();

  const form = render(<ProfileForm profile={gateway} onSave={vi.fn()} />);
  fireEvent.click(screen.getByRole("button", { name: "Advanced" }));
  expect(screen.getByLabelText("Large tier model")).toBeInTheDocument();
  expect(screen.getByLabelText("Medium tier model")).toBeInTheDocument();
  expect(screen.getByLabelText("Small tier model")).toBeInTheDocument();
  expect(matching(form.container, PRODUCT)).toEqual([]);
  cleanup();

  render(<ChatView sessionKey="k1" title="My chat" profileName="Work" cwd="/tmp/project" />);
  push({
    kind: "ready",
    agentSessionId: "s1",
    model: "m-big-1",
    permissionMode: "default",
    cwd: "/tmp/project",
    mcpServers: [],
    slashCommands: [],
  });
  push({
    kind: "models",
    models: [
      {
        value: "default",
        displayName: "Default (recommended)",
        description: "Picks for you",
        effortLevels: ["low", "high"],
        resolvedModel: "m-big-1",
      },
      {
        value: "big",
        displayName: "Big 1",
        description: "Largest synthetic model",
        effortLevels: ["low", "high"],
        resolvedModel: "m-big-1",
      },
    ],
    current: "default",
    effort: "high",
  });
  expect(screen.getByRole("button", { name: /^Mode: / })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /^Effort: / })).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /^Model: / }));
  expect(screen.getByRole("menu", { name: "Model" })).toBeInTheDocument();
  expect(matching(document.body, PRODUCT)).toEqual([]);
});

test("connection_types_name_no_provider", async () => {
  mocks.profilesList.mockResolvedValue([inherit, gateway, keyed, cloudA, cloudB]);
  const panel = render(<ProfilesPanel />);
  await screen.findByRole("button", { name: "Cloud two" });
  expect(matching(panel.container, PROVIDER)).toEqual([]);
  cleanup();

  for (const profile of [gateway, keyed, cloudA, cloudB]) {
    const form = render(<ProfileForm profile={profile} onSave={vi.fn()} />);
    expect(screen.getByRole("button", { name: /save/i })).toBeInTheDocument();
    expect(matching(form.container, PROVIDER)).toEqual([]);
    cleanup();
  }
});
