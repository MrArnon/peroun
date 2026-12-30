import { emit } from "@tauri-apps/api/event";
import { button, click, frames, typeInto, until } from "./drive";
import { sendAgentEvent } from "./fake";
import { dir } from "./parts";
import type { Release11State } from "./release11";
import { BAD_NAME, COMMIT_MESSAGE, DROPPED, PLAN_FEEDBACK, PLUGIN_SERVER } from "./release11Data";
import { EXTRA_STEPS } from "./release11ExtraSteps";

const paneAt = (n: number) => document.querySelectorAll<HTMLElement>(".pane")[n] ?? null;

const buttonIn = (root: Element | null, name: string) =>
  [...(root?.querySelectorAll<HTMLButtonElement>("button") ?? [])].find(
    (b) => b.getAttribute("aria-label") === name || b.textContent?.trim() === name,
  ) ?? null;

const labelStarts = (start: string) =>
  [...document.querySelectorAll<HTMLButtonElement>("button")].find((b) =>
    b.getAttribute("aria-label")?.startsWith(start),
  );

const tabIn = (n: number, text: string) =>
  [...(paneAt(n)?.querySelectorAll<HTMLElement>('[role="tab"]') ?? [])].find((t) =>
    t.textContent?.includes(text),
  ) ?? null;

const rowsText = (n: number) => paneAt(n)?.querySelector(".xterm-rows")?.textContent ?? "";

async function openTerminal(n = 0) {
  (await until(() => buttonIn(paneAt(n), "Open a terminal in this folder"))).click();
  await until(() => tabIn(n, "Terminal — granite")?.getAttribute("aria-selected") === "true");
  await until(() => rowsText(n).includes("you@demo"));
}

async function openChanges() {
  (await until(() => labelStarts("Changes, "))).click();
  await until(() => document.querySelector('.changes[aria-label="Changes"]'));
}

const radio = (label: string) =>
  [...document.querySelectorAll<HTMLLabelElement>(".changes-sides label")]
    .find((l) => l.textContent?.startsWith(label))
    ?.querySelector<HTMLInputElement>("input") ?? null;

const treeRow = (name: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="tree"] [role="treeitem"]')].find((r) => {
    const label = r.getAttribute("aria-label") ?? "";
    return label === name || label.startsWith(`${name},`);
  });

const menuItem = (name: string) =>
  until(() =>
    [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((m) =>
      m.textContent?.trim().startsWith(name),
    ),
  );

const readyWith = (name: string) =>
  sendAgentEvent(
    `demo-${name}`,
    {
      kind: "ready",
      agentSessionId: `demo-${name}`,
      model: "demo-medium",
      permissionMode: "auto",
      cwd: dir(name),
      mcpServers: [{ name: PLUGIN_SERVER, status: "failed" }],
      slashCommands: [],
    },
    100,
  );

export const RELEASE11_STEPS: Record<Release11State, () => Promise<void>> = {
  "p10-plan-card": async () => {
    const box = await until(() =>
      document.querySelector<HTMLTextAreaElement>('textarea[aria-label="Feedback"]'),
    );
    typeInto(box, PLAN_FEEDBACK);
    await until(() => button("Send and keep planning"));
  },
  "p10-plugins-marker": async () => {
    // The marker counts servers from a ready event sent after the listener is set up.
    await until(() => document.querySelectorAll(".composer textarea").length === 2);
    await frames();
    await readyWith("kestrel");
    await readyWith("lumen");
    const marker = await until(() => {
      const b = labelStarts("Plugins and MCP");
      return b?.getAttribute("aria-label")?.includes(PLUGIN_SERVER) ? b : null;
    });
    marker.click();
    (
      await until(() => document.querySelector<HTMLElement>('[role="tab"][id$="-tab-mcp"]'))
    ).click();
    await until(() => document.querySelector(".mcp-problems"));
    // Check now runs the health commands only once their settings are read.
    await until(() => document.querySelector(".mcp-interval select:enabled"));
    await click("Check now");
    await until(() => document.querySelector(".mcp-problems")?.textContent?.includes("Added by"));
  },
  "p10-terminal-moved": async () => {
    await openTerminal(0);
    const tab = await until(() => tabIn(0, "Terminal — granite"));
    tab.focus();
    tab.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "ArrowRight",
        code: "ArrowRight",
        altKey: true,
        shiftKey: true,
        bubbles: true,
      }),
    );
    await until(() => tabIn(1, "Terminal — granite")?.getAttribute("aria-selected") === "true");
    await until(() => rowsText(1).includes("you@demo"));
  },
  "p10-terminal-drop": async () => {
    await openTerminal(0);
    await frames();
    const host = await until(() => paneAt(0)?.querySelector<HTMLElement>(".xterm-screen"));
    const box = host.getBoundingClientRect();
    await emit("tauri://drag-drop", {
      paths: DROPPED,
      position: { x: box.left + box.width / 2, y: box.top + box.height / 2 },
    });
    await until(() => rowsText(0).includes("logo final.png"));
  },
  "p10-diff-wide": async () => {
    await openChanges();
    await until(() => document.querySelector(".changes-diff-pane .diff-line.diff-add"));
  },
  "p10-stage": async () => {
    await openChanges();
    (await until(() => radio("Not staged"))).click();
    await until(() => labelStarts("Stage hunk 1 of"));
    await click("More sync actions");
    (await menuItem("Fetch")).click();
    await until(() => buttonIn(document.querySelector(".scm-line"), "Stop"), 6000);
  },
  "p10-commit": async () => {
    await openChanges();
    const message = await until(() =>
      document.querySelector<HTMLTextAreaElement>('textarea[aria-label="Commit message"]'),
    );
    typeInto(message, COMMIT_MESSAGE);
    const commit = await until(() => {
      const b = button("Commit");
      return b && !b.getAttribute("aria-disabled") && !b.disabled ? b : null;
    });
    commit.click();
    await until(() => document.querySelector(".scm .changes-error"));
    await click("Show output");
    await until(() => document.querySelector('.changes-output[role="log"]'));
    (await until(() => document.querySelector<HTMLButtonElement>(".scm-branch"))).click();
    await until(() => document.querySelector('[role="menu"][aria-label="Branches"]'));
  },
  "p10-file-actions": async () => {
    await click("Files");
    const src = await until(() => treeRow("src"));
    const at = src.getBoundingClientRect();
    src.dispatchEvent(
      new MouseEvent("contextmenu", {
        bubbles: true,
        cancelable: true,
        clientX: at.left + 20,
        clientY: at.top + at.height / 2,
      }),
    );
    (await menuItem("New file…")).click();
    const field = await until(() =>
      document.querySelector<HTMLInputElement>('input[aria-label="New file name"]'),
    );
    typeInto(field, BAD_NAME);
    await until(() => document.querySelector(".explorer-field-line"));
  },
  "p10-sign-in": async () => {
    await until(() => button("Sign in with the agent's command: sign in in a terminal"));
    await click("Settings");
    await until(() =>
      [...document.querySelectorAll(".agent-auth p")].some((p) =>
        p.textContent?.startsWith("Sign-in: Signed in as"),
      ),
    );
    await until(
      () =>
        ![...document.querySelectorAll(".agent-auth p")].some((p) =>
          p.textContent?.includes("Checking…"),
        ),
    );
    document.querySelector(".agent-settings")?.scrollIntoView({ block: "start" });
  },
  "p10-tools-unfolded": async () => {
    await until(() => document.querySelectorAll(".tool-toggle").length >= 3);
    await click("Unfold all tool details");
    await until(() => button("Fold all tool details"));
  },
  "p10-four-panes": async () => {
    await until(() => document.querySelectorAll(".composer textarea").length === 4);
  },
  "p10-links": async () => {
    await until(() => document.querySelectorAll(".pane a, .pane [role='link']").length >= 3);
  },
  "p10-other-folders": async () => {
    await until(() => button("Other folders"));
  },
  ...EXTRA_STEPS,
};
