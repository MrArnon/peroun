import { emit } from "@tauri-apps/api/event";
import { interruptedList } from "../api";
import { QUIT_EVENT } from "../editor/dirty";
import { notifyAttention } from "../notify";
import { setInterrupted } from "../workspace/interruptedMarks";
import { AGENT_STEPS } from "./agentSteps";
import { COMPOSER_STEPS } from "./composerSteps";
import { CONFIG_STEPS } from "./configSteps";
import { button, byLabel, click, frames, typeInto, until } from "./drive";
import { EDITOR_STEPS } from "./editorSteps";
import { sendAgentEvent } from "./fake";
import { FOLLOW_UP_STEPS } from "./followUpSteps";
import { RELEASE11_STEPS } from "./release11Steps";
import { P11_STEPS } from "./release111Steps";
import { CUT_OFF, UNFINISHED } from "./release130Quit";
import { R131_STEPS } from "./release131Steps";
import { RELEASE_STEPS } from "./releaseSteps";
import type { CheckState, DemoState, ManagerState } from "./scenes";
import { VIEWER_STEPS } from "./viewerSteps";

const fieldNamed = (label: string) => {
  const found = [...document.querySelectorAll<HTMLLabelElement>(".mcp-field label")].find(
    (l) => l.textContent === label,
  );
  return found
    ? (document.getElementById(found.htmlFor) as HTMLInputElement | HTMLTextAreaElement | null)
    : null;
};

const fill = async (find: () => HTMLInputElement | HTMLTextAreaElement | null, value: string) =>
  typeInto(await until(find), value);

const openManager = async (tab?: string) => {
  await click("Plugins and MCP");
  if (tab) await click(tab);
};

const checkServers = async () => {
  await openManager("MCP servers");
  // Check now runs the health commands only once their settings are read.
  await until(() => document.querySelector(".mcp-interval select:enabled"));
  await click("Check now");
  await until(() => button("metrics"));
};

const openAddForm = async (name: string) => {
  await openManager("MCP servers");
  await click("Add server");
  await fill(() => fieldNamed("Name"), name);
};

const showAvailable = async () => {
  await openManager();
  await click("Show available plugins");
  await until(() => byLabel("Available plugins"));
};

const choose = (select: HTMLSelectElement, value: string) => {
  Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")?.set?.call(select, value);
  select.dispatchEvent(new Event("change", { bubbles: true }));
};

const MANAGER_STEPS: Record<ManagerState, () => Promise<void>> = {
  plugins: async () => {
    await openManager();
    (await until(() => byLabel<HTMLButtonElement>("slow-indexer"))).click();
  },
  "plugin-details": async () => {
    await openManager();
    await click("code-review");
  },
  "install-menu": async () => {
    await openManager();
    await click("Show available plugins");
    await click("Install release-notes");
  },
  "reload-banner": async () => {
    await openManager();
    (await until(() => byLabel<HTMLButtonElement>("test-runner"))).click();
    await until(() => button("Reload open sessions"));
  },
  marketplaces: () => openManager("Marketplaces"),
  "mcp-servers": checkServers,
  "mcp-details-keychain": async () => {
    await checkServers();
    await click("docs-search");
  },
  "mcp-details-config": async () => {
    await checkServers();
    await click("files");
  },
  "mcp-add-program": async () => {
    await openAddForm("demo-files");
    await fill(() => fieldNamed("Program"), "node");
    await fill(() => fieldNamed("Arguments"), "files.js\n--root\n/work/demo/alpha");
    await click("Add variable");
    await fill(() => byLabel("Variable name 1"), "FILES_API_KEY");
    await fill(() => byLabel("Value 1"), "fake-token-0000");
  },
  "mcp-add-web": async () => {
    await openAddForm("demo-docs");
    const web = [...document.querySelectorAll("label.mcp-choice")].find(
      (l) => l.textContent?.trim() === "Web address (HTTP)",
    );
    web?.querySelector("input")?.click();
    await fill(() => fieldNamed("URL"), "https://docs.example.test/mcp");
    await click("Add header");
    await fill(() => byLabel("Header name 1"), "Authorization");
    await fill(() => byLabel("Value 1"), "Bearer fake-token-0000");
  },
  "problem-marker": async () => {
    // The marker counts servers from a session's ready event, sent after the listener is set up.
    await until(() => document.getElementById("dot-chat:demo-alpha"));
    await sendAgentEvent(
      "demo-alpha",
      {
        kind: "ready",
        agentSessionId: "demo-alpha",
        model: "demo-medium",
        permissionMode: "auto",
        cwd: "/work/demo/alpha",
        mcpServers: [
          { name: "build-cache", status: "failed" },
          { name: "issue-tracker", status: "needs-auth" },
          { name: "docs-search", status: "connected" },
        ],
        slashCommands: [],
      },
      100,
    );
  },
  "available-long": showAvailable,
  "available-filter": async () => {
    await showAvailable();
    choose(await until(() => byLabel<HTMLSelectElement>("Marketplace")), "m:local-plugins");
    await fill(() => byLabel<HTMLInputElement>("Search plugins"), "harbor");
  },
  "available-details": async () => {
    await showAvailable();
    await click("harbor-beacon-15 details");
  },
  "actions-menu-last-row": async () => {
    await openManager();
    const last = await until(() => button("More actions for installed-harbor-40"));
    const panel = last.closest<HTMLElement>(".plg-panel");
    if (panel) panel.scrollTop = panel.scrollHeight;
    // The panel's scroll event would close a menu opened before it lands.
    await frames();
    last.click();
  },
  "mcp-actions-menu": async () => {
    await checkServers();
    await click("More actions for docs-search");
  },
};

const CHECK_STEPS: Record<CheckState, () => Promise<void>> = {
  "long-text": async () => {
    // The list opens at its end and renders only rows in view; a row scrolled away loses its state.
    const scroller = await until(() => {
      const found = document.querySelector(".message-list [data-virtuoso-scroller]");
      return found && (found.scrollTop > 0 || found.scrollHeight === 0) ? found : null;
    });
    await frames();
    scroller.scrollTop = 0;
    await frames();
    (await until(() => document.querySelector<HTMLButtonElement>(".tool-toggle"))).click();
  },
  notifications: async () => {
    await notifyAttention("alpha", "needsYou", false, "demo-alpha");
    await click("Settings");
    await click("Send a test notification");
  },
  modes: async () => {
    await until(() => document.getElementById("dot-chat:demo-beta"));
    await sendAgentEvent("demo-zeta", { kind: "error", message: "The index rebuild failed." }, 100);
    (await until(() => document.querySelector<HTMLTextAreaElement>(".composer textarea"))).focus();
  },
};

// Each scene is a new window, which asks for its records again.
const askInterrupted = async () => {
  const list = await interruptedList();
  setInterrupted(() => list ?? []);
};

// Repeats an action until its result shows, as the listener may not be set up yet.
const repeatUntil = async (act: () => void, shown: () => boolean, tries = 100) => {
  for (let i = 0; i < tries && !shown(); i++) {
    act();
    await new Promise((r) => setTimeout(r, 100));
  }
  if (!shown()) throw new Error("demo: the expected element never appeared");
};

// Nothing a user does opens these, so the steps bring them up once the app listens.
const QUIT_STEPS = {
  "p13-quit-dialog": async () => {
    await askInterrupted();
    await repeatUntil(
      () => void emit(QUIT_EVENT, { dirty: 0, sessions: UNFINISHED }).catch(() => {}),
      () => document.querySelector('[role="alertdialog"]') !== null,
    );
  },
  "p13-interrupted": async () => {
    await askInterrupted();
    await repeatUntil(
      () =>
        document.querySelector<HTMLElement>(`[role="option"][aria-label^="${CUT_OFF}"]`)?.click(),
      () => document.querySelector(".interrupted-line") !== null,
    );
  },
};

// Steps that bring the rendered app to the state, as a user would.
export const STEPS: Partial<Record<DemoState, () => Promise<void>>> = {
  ...MANAGER_STEPS,
  ...CHECK_STEPS,
  ...COMPOSER_STEPS,
  ...VIEWER_STEPS,
  ...FOLLOW_UP_STEPS,
  ...EDITOR_STEPS,
  ...AGENT_STEPS,
  ...CONFIG_STEPS,
  ...RELEASE_STEPS,
  ...RELEASE11_STEPS,
  ...P11_STEPS,
  ...QUIT_STEPS,
  ...R131_STEPS,
  settings: async () => (await until(() => button("Settings"))).click(),
  "p12-settings-folds": async () => (await until(() => button("Settings"))).click(),
  "p12-activity-ticks": P11_STEPS["p11-activity-menu"],
  "p13-settings-folded": async () => (await until(() => button("Settings"))).click(),
  "p13-node-old": async () => (await until(() => button("Settings"))).click(),
  "new-session": async () => (await until(() => button("New session"))).click(),
  "mode-menu": async () => {
    await click("Mode: Auto");
    await click("More");
  },
  "model-menu": () => click("Model: Medium model"),
  "effort-menu": () => click("Effort: High"),
  "first-prompt": async () => {
    const box = await until(() =>
      document.querySelector<HTMLTextAreaElement>('textarea[aria-label="Message"]'),
    );
    box.focus();
    typeInto(box, "/");
  },
  groups: () => click("Options for alpha"),
  live: async () => {
    // alpha's mark comes from its hydrated history, which lands after the event listener is set up.
    await until(() => document.getElementById("dot-chat:demo-alpha"));
    await sendAgentEvent("demo-gamma", { kind: "closed", reason: "The agent exited." }, 4);
  },
  "profile-error": async () => {
    (await until(() => button("Settings"))).click();
    (await until(() => button("Team gateway"))).click();
    const name = await until(() => {
      const label = [...document.querySelectorAll(".profile-form label")].find(
        (l) => l.firstChild?.textContent?.trim() === "Name",
      );
      const input = label?.querySelector("input");
      return input?.value === "Team gateway" ? input : null;
    });
    typeInto(name, "");
    (await until(() => button("Save"))).click();
  },
  attention: async () => {
    // beta's mark comes from its hydrated history, which lands after the event listener is set up.
    await until(() => document.getElementById("dot-chat:demo-beta"));
    await sendAgentEvent("demo-gamma", { kind: "turnEnd", isError: false, durationMs: 4200 }, 100);
    await sendAgentEvent(
      "demo-delta",
      { kind: "error", message: "The index rebuild failed." },
      100,
    );
  },
};
