import { emit } from "@tauri-apps/api/event";
import { frames, typeInto, until } from "./drive";
import type { FollowUpState } from "./followUp";

const view = (name: string) =>
  document
    .querySelector(`[role="toolbar"][aria-label="${name}"]`)
    ?.closest<HTMLElement>(".viewer") ?? null;

const inView = <T extends HTMLElement>(name: string, selector: string) =>
  view(name)?.querySelector<T>(selector) ?? null;

const buttonIn = (name: string, label: string) =>
  [...(view(name)?.querySelectorAll<HTMLButtonElement>("button") ?? [])].find(
    (b) => b.getAttribute("aria-label") === label || b.textContent?.trim() === label,
  ) ?? null;

const press = async (name: string, label: string) =>
  (await until(() => buttonIn(name, label))).click();

async function opened() {
  await until(() => document.querySelector(".composer textarea"));
  // The menu's listener is set up after the first render.
  await frames();
  await emit("menu-action", "openFile");
  await until(() => document.querySelector(".viewer"));
}

const LIMITS = "limits.ts";
const CLIP = "/work/demo/beta/media/demo-clip.mkv";

// A comment on a line the pointer rests on, or on the lines selected in the gutter.
async function comment(button: string, text: string) {
  await press(LIMITS, button);
  const box = await until(() => inView<HTMLTextAreaElement>(LIMITS, ".review-box textarea"));
  typeInto(box, text);
  const form = box.closest("form");
  const add = await until(() =>
    [...(form?.querySelectorAll<HTMLButtonElement>("button") ?? [])].find(
      (b) => b.textContent === "Add" && !b.disabled,
    ),
  );
  add.click();
  await until(() => !inView(LIMITS, ".review-box"));
}

// The list draws only the lines in view, so a short window scrolls down to the line first.
const lineIn = (key: string, part: string) =>
  until(() => {
    const found = inView<HTMLElement>(LIMITS, `[data-rv="${key}"] ${part}`);
    const list = inView<HTMLElement>(LIMITS, "[data-virtuoso-scroller]");
    if (!found && list) list.scrollTop += 120;
    return found;
  });

// A change's buttons above the drawn lines: back to the top, then down to them.
async function pressInList(label: string) {
  const list = inView<HTMLElement>(LIMITS, "[data-virtuoso-scroller]");
  if (!buttonIn(LIMITS, label) && list) {
    list.scrollTop = 0;
    await frames();
  }
  const found = await until(() => {
    const b = buttonIn(LIMITS, label);
    if (!b && list) list.scrollTop += 120;
    return b;
  });
  found.click();
}

async function hoverLine(key: string) {
  (await lineIn(key, ".code-text")).dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));
}

const gutter = async (key: string, shiftKey = false) =>
  (await lineIn(key, ".code-gutter")).dispatchEvent(
    new MouseEvent("click", { bubbles: true, shiftKey }),
  );

const choose = async (name: string, label: string) => {
  const radio = await until(() =>
    [...(view(name)?.querySelectorAll("label") ?? [])].find((l) => l.textContent === label),
  );
  radio.querySelector("input")?.click();
};

const statusHas = (name: string, text: string) =>
  until(() => inView(name, ".tv-status")?.textContent?.includes(text));

export const FOLLOW_UP_STEPS: Record<FollowUpState, () => Promise<void>> = {
  "review-comments": async () => {
    await opened();
    await press(LIMITS, "Accept change at lines 6 to 7");
    await until(() => inView(LIMITS, ".accepted"));
    await hoverLine("n7");
    await comment("Comment on line 7", "Is thirty seconds enough for the slow exports?");
    await hoverLine("n20");
    await comment("Comment on line 20", "Name the two-minute cap in the guide too.");
    await press(LIMITS, "Send to session ▾");
    await until(() => document.querySelector('[role="menu"][aria-label="Send to session"]'));
  },
  "review-diff": async () => {
    await opened();
    await choose(LIMITS, "Diff");
    await choose(LIMITS, "Side by side");
    await gutter("o18");
    await gutter("o21", true);
    await comment("Comment on lines 18 to 21", "Keep these names; the clamp reads better inline.");
    await pressInList("Reject change at lines 6 to 7");
    await until(() => inView(LIMITS, ".review-status")?.textContent?.includes("Change rejected"));
  },
  "table-filters": async () => {
    await opened();
    await press("shipments.csv", "Filter");
    typeInto(
      await until(() => inView<HTMLInputElement>("shipments.csv", '[aria-label="Filter depot"]')),
      "north",
    );
    await press("shipments.csv", "Condition for weight_kg: contains");
    const gt = await until(() =>
      [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find(
        (i) => i.textContent === ">",
      ),
    );
    gt.click();
    typeInto(
      await until(() =>
        inView<HTMLInputElement>("shipments.csv", '[aria-label="Filter weight_kg"]'),
      ),
      "20",
    );
    await statusHas("shipments.csv", "1,234 of 12,345 rows");
  },
  "table-sql": async () => {
    await opened();
    await press("shipments.csv", "SQL");
    const sql = await until(() => inView<HTMLTextAreaElement>("shipments.csv", ".tv-sql textarea"));
    typeInto(sql, "SELECT * FROM t WHERE weight_kg > 5 ORDER BY shipped");
    await press("shipments.csv", "Run");
    await until(() => inView("shipments.csv", ".tv-sql-line")?.textContent?.includes("cut at"));
  },
  "table-isolated": async () => {
    await opened();
    await statusHas("readings.parquet", "Read in a separate process");
  },
  "html-files": async () => {
    await opened();
    await until(() => inView("index.html", ".html-count-group"));
  },
  "slides-layout": async () => {
    await opened();
    await until(() => inView("quarter.pptx", ".slide-picture img"));
  },
  "notebook-widgets": async () => {
    await opened();
    await until(() => inView("tuning.ipynb", ".nb-error"));
  },
  "pdf-outline": async () => {
    await opened();
    await press("handbook.pdf", "Outline");
    await until(() => inView("handbook.pdf", '[role="treeitem"]'));
  },
  // Open File hands a file of this kind to the default app; a closed tab reopens as the view.
  "system-preview": async () => {
    await until(() => document.querySelector(".composer textarea"));
    await frames();
    const { pushClosed } = await import("../workspace/closedTabs");
    pushClosed({ kind: "viewer", path: CLIP, line: null, mode: "file", cwd: null });
    await emit("menu-action", "reopenTab");
    await press("demo-clip.mkv", "Show a preview from the system");
    await until(() => inView("demo-clip.mkv", ".system-preview-image"));
  },
  "pane-drop": async () => {
    await until(() => document.querySelectorAll(".composer textarea").length > 1);
    const target = await until(() => document.querySelectorAll(".pane-drop")[1]?.parentElement);
    const r = target.getBoundingClientRect();
    const s = window.devicePixelRatio || 1;
    const position = { x: (r.left + r.width / 2) * s, y: (r.top + r.height / 3) * s };
    const paths = ["/work/demo/beta/notes/plan.md"];
    // The pane listens once its drop module has loaded.
    await until(() => {
      void emit("tauri://drag-enter", { paths, position });
      void emit("tauri://drag-over", { position });
      return document.querySelector(".pane-drop[data-over]");
    });
  },
};
