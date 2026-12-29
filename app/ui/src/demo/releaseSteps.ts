import { emit } from "@tauri-apps/api/event";
import { notifyAttention } from "../notify";
import { button, click, frames, typeInto, until } from "./drive";
import { press, viewOf } from "./editorSteps";
import type { ReleaseState } from "./release";
import { LIBS } from "./releaseData";

const box = (n = 0) =>
  until(() => document.querySelectorAll<HTMLTextAreaElement>(".composer textarea")[n]);

const paneAt = (n: number) => document.querySelectorAll<HTMLElement>(".pane")[n] ?? null;

const buttonIn = (root: Element | null, name: string) =>
  [...(root?.querySelectorAll<HTMLButtonElement>("button") ?? [])].find(
    (b) => b.getAttribute("aria-label") === name || b.textContent?.trim() === name,
  ) ?? null;

const choice = (name: string) =>
  until(() =>
    [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"], [role="menuitem"]')].find(
      (m) => m.textContent?.trim().startsWith(name),
    ),
  );

const tree = () => until(() => document.querySelector('[role="tree"][aria-label="Files"]'));

const rowsNamed = (name: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="tree"] [role="treeitem"]')].filter((r) => {
    const label = r.getAttribute("aria-label") ?? "";
    return label === name || label.startsWith(`${name},`);
  });

const row = (name: string, n = 0) => until(() => rowsNamed(name)[n]);

// Rows draw again as the tree changes, so each check finds the row afresh.
const expand = async (name: string, open = true, n = 0) => {
  const r = await row(name, n);
  if ((r.getAttribute("aria-expanded") === "true") !== open)
    r.querySelector<HTMLElement>("[data-twisty]")?.click();
  await until(() => rowsNamed(name)[n]?.getAttribute("aria-expanded") === String(open));
};

// A pointer event, or a mouse event of the same type where the page has no pointer events.
const pointer = (type: string, init: PointerEventInit) =>
  typeof PointerEvent === "function"
    ? new PointerEvent(type, { bubbles: true, ...init })
    : Object.assign(new MouseEvent(type, { bubbles: true, ...init }), {
        pointerId: init.pointerId,
      });

async function openFiles() {
  await box();
  await frames();
  await click("Files");
  await tree();
}

async function opened() {
  await box();
  // The menu's listener is set up after the first render.
  await frames();
  await emit("menu-action", "openFile");
  await until(() => document.querySelector(".viewer"));
}

export const RELEASE_STEPS: Record<ReleaseState, () => Promise<void>> = {
  "p9-new-session": async () => {
    await until(() =>
      document.querySelector(".composer-status")?.textContent?.includes("Starting"),
    );
    await click("Mode: Default");
    (await choice("Plan")).click();
    await until(() => button("Mode: Plan"));
  },
  "p9-slash": async () => {
    const b = await box();
    await until(() => button("Model: Medium model"));
    b.focus();
    typeInto(b, "/dra");
    await until(() => document.querySelector('[role="listbox"][aria-label="Slash commands"]'));
  },
  "p9-two-widths": async () => {
    await box(1);
    const narrow = await until(() => buttonIn(paneAt(1), "Model: Medium model"));
    await frames();
    narrow.click();
    await until(() => paneAt(1)?.querySelector('[role="menu"]'));
  },
  "p9-context": async () => {
    await until(() => document.querySelectorAll(".context-bar").length === 2);
  },
  "p9-tools-folded": async () => {
    await until(() => document.querySelectorAll(".tool-toggle").length >= 3);
  },
  "p9-tasks-bar": async () => {
    const strip = await until(() =>
      document.querySelector<HTMLButtonElement>(".tasks-bar .tasks-strip"),
    );
    strip.click();
    await until(() => document.querySelector(".tasks-panel, [role='list'][aria-label='Tasks']"));
  },
  "p9-find": async () => {
    await box();
    await frames();
    await emit("menu-action", "openFile");
    (await until(() => buttonIn(paneAt(0), "Edit"))).click();
    const dom = await until(() => paneAt(0)?.querySelector<HTMLElement>(".cm-editor"));
    const view = await until(() => viewOf(dom));
    await frames();
    view.focus();
    press(view, "f", "KeyF");
    const find = await until(() => dom.querySelector<HTMLInputElement>(".find-field[name=search]"));
    typeInto(find, "retry");
    await until(() => dom.querySelector(".find-count")?.textContent === "5 matches");
    for (let n = 0; n < 2; n++) (await until(() => buttonIn(dom, "Next match")))?.click();
    await until(() => dom.querySelector(".find-count")?.textContent === "2 of 5");
  },
  "p9-search": async () => {
    await box();
    await frames();
    await click("Search");
    await until(() => document.querySelector(".search-include-field"));
  },
  "p9-transcript": async () => {
    const r = await until(() =>
      document.querySelector<HTMLElement>('[role="option"][aria-label^="Explain the cache"]'),
    );
    r.click();
    await until(() => button("Continue in chat"));
  },
  "p9-new-file": async () => {
    await opened();
    await until(() => document.querySelector(".code-summary")?.textContent === "Not committed yet");
  },
  "p9-panes": async () => {
    const divider = await until(() =>
      document.querySelector<HTMLElement>('[role="separator"][aria-label="Resize panes 1 and 2"]'),
    );
    divider.focus();
  },
  "p9-tree-drag": async () => {
    await openFiles();
    await expand("ui-kit");
    await expand("src");
    const file = await row("Badge.tsx");
    const at = file.getBoundingClientRect();
    const target = (await box()).getBoundingClientRect();
    const from = { x: at.left + 20, y: at.top + at.height / 2 };
    file.dispatchEvent(
      pointer("pointerdown", { button: 0, pointerId: 7, clientX: from.x, clientY: from.y }),
    );
    // The drag's code loads on the press; moves before it are not seen.
    await until(() => document.querySelector(".explorer-hint"));
    await frames();
    const to = { x: target.left + target.width / 2, y: target.top + target.height / 2 };
    for (const [x, y] of [
      [from.x + 10, from.y + 4],
      [to.x, to.y],
    ])
      window.dispatchEvent(
        pointer("pointermove", { pointerId: 7, clientX: x, clientY: y, shiftKey: true }),
      );
    await until(() => document.querySelector(".tree-drag")?.textContent?.includes("@mention"));
  },
  "p9-nested": async () => {
    await openFiles();
    for (const name of ["ui-kit", "report-engine"]) {
      await expand(name);
      await until(() => rowsNamed(name)[0]?.getAttribute("aria-label") !== name);
    }
    await expand("packages");
    for (const lib of LIBS) {
      await expand(lib);
      await expand(lib, false);
    }
    await expand("packages", false);
    await expand("vendor-sdk");
    await until(() => document.querySelector(".explorer-repo-note"));
    await expand("src", true, 0);
    await expand("src", true, 1);
    await until(() => rowsNamed("Badge.tsx")[0]);
  },
  "p9-link-menu": async () => {
    const link = await until(() =>
      [...document.querySelectorAll<HTMLElement>(".file-link")].find((l) =>
        l.textContent?.includes("report.md"),
      ),
    );
    const at = link.getBoundingClientRect();
    link.dispatchEvent(
      new MouseEvent("contextmenu", {
        bubbles: true,
        cancelable: true,
        clientX: at.left + 4,
        clientY: at.bottom,
      }),
    );
    await choice("Open with…");
  },
  "p9-notify": async () => {
    await notifyAttention("beta", "finished", false, "demo-beta");
    await until(() => document.querySelector(".notice"));
    await click("Settings");
    const inFront = await until(() =>
      [...document.querySelectorAll("label")]
        .find((l) => l.textContent?.includes("Also notify while Peroun is in front"))
        ?.querySelector("input"),
    );
    inFront.click();
    await click("Send a test notification");
    await until(() =>
      [...document.querySelectorAll("button")].find((b) => b.textContent?.startsWith("Sending in")),
    );
  },
  "p9-html-styles": async () => {
    await opened();
    await until(() => document.querySelector(".viewer iframe"));
  },
};
