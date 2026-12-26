import { emit } from "@tauri-apps/api/event";
import { currentPlatform } from "../keyboard";
import { frames, typeInto, until } from "./drive";
import type { ViewerState } from "./viewers";
import { BETA } from "./viewerTexts";

const toolbar = (name: string) =>
  document.querySelector<HTMLElement>(`[role="toolbar"][aria-label="${name}"]`);

const inView = <T extends HTMLElement>(name: string, selector: string) =>
  toolbar(name)?.closest(".viewer")?.querySelector<T>(selector) ?? null;

// The menu's listener is set up after the first render, so the first press waits for it.
const ready = async () => {
  await until(() => document.querySelector(".composer textarea"));
  await frames();
};

async function pick(pane = 1) {
  const shown = document.querySelectorAll(".viewer").length;
  if (pane > 1) await emit("menu-action", `focusPane${pane}`);
  await emit("menu-action", "openFile");
  await until(() => document.querySelectorAll(".viewer").length > shown);
}

const press = (el: Element, key: string, mod = false) => {
  const mac = currentPlatform() === "mac";
  el.dispatchEvent(
    new KeyboardEvent("keydown", {
      key,
      code: key.length === 1 ? `Key${key.toUpperCase()}` : key,
      bubbles: true,
      metaKey: mod && mac,
      ctrlKey: mod && !mac,
    }),
  );
};

const choose = async (label: string, name = "beta.ts") => {
  const radio = await until(() =>
    [...(toolbar(name)?.closest(".viewer")?.querySelectorAll("label") ?? [])].find(
      (l) => l.textContent === label,
    ),
  );
  radio.querySelector("input")?.click();
};

const clickIn = async (name: string, text: string) =>
  (
    await until(() =>
      [...(toolbar(name)?.closest(".viewer")?.querySelectorAll("button") ?? [])].find(
        (b) => b.textContent?.trim() === text,
      ),
    )
  ).click();

const opened = async () => {
  await ready();
  await pick();
};

export const VIEWER_STEPS: Record<ViewerState, () => Promise<void>> = {
  "viewer-code": async () => {
    const link = await until(() =>
      [...document.querySelectorAll<HTMLElement>(".file-link")].find((l) =>
        l.textContent?.startsWith("src/beta.ts"),
      ),
    );
    link.click();
    await clickIn("beta.ts", "Find");
    const field = await until(() => document.querySelector<HTMLInputElement>(".code-find input"));
    typeInto(field, BETA.find);
    await until(() => /of 5/.test(document.querySelector(".code-find")?.textContent ?? ""));
    press(field, "Enter");
  },
  "viewer-code-changes": opened,
  "viewer-diff-side": async () => {
    await opened();
    await choose("Diff");
    await choose("Side by side");
  },
  "viewer-diff-inline": async () => {
    await opened();
    await choose("Diff");
  },
  "viewer-table": async () => {
    await opened();
    const head = await until(() => inView<HTMLButtonElement>("orders.csv", '[data-head="3"]'));
    head.click();
    await until(() => head.closest('[aria-sort="ascending"]'));
    (
      await until(() =>
        inView<HTMLElement>("orders.csv", '[aria-rowindex="4"] [aria-colindex="5"]'),
      )
    ).click();
  },
  "viewer-sheet": async () => {
    await opened();
    (
      await until(() =>
        inView<HTMLElement>("ledger.xlsx", '[aria-rowindex="2"] [aria-colindex="5"]'),
      )
    ).click();
  },
  "viewer-image": async () => {
    await opened();
    await pick(2);
    await clickIn("card.png", "100%");
  },
  "viewer-pdf": async () => {
    await opened();
    const scroller = await until(() => inView("manual.pdf", ".pdf-scroller"));
    press(scroller, "f", true);
    const field = await until(() => inView<HTMLInputElement>("manual.pdf", ".pdf-find input"));
    typeInto(field, "lantern");
    press(field, "Enter");
  },
  "viewer-markdown": opened,
  "viewer-html": async () => {
    await opened();
    await pick(2);
    const source = await until(() => {
      const second = document.querySelectorAll(`[role="toolbar"][aria-label="hostile.html"]`)[1];
      return [...(second?.closest(".viewer")?.querySelectorAll("button") ?? [])].find(
        (b) => b.textContent === "Source",
      );
    });
    source.click();
  },
  "viewer-notebook": opened,
  "viewer-docx": opened,
  "viewer-pptx": async () => {
    await opened();
    await clickIn("theta.pptx", "Notes");
  },
  "viewer-errors": async () => {
    await opened();
    await pick(2);
    await pick(3);
  },
};
