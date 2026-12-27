import type { EditorView } from "@codemirror/view";
import { emit } from "@tauri-apps/api/event";
import { currentPlatform } from "../keyboard";
import { button, click, frames, typeInto, until } from "./drive";
import { BETA_PATH, type EditorState } from "./editors";
import { changeOnDisk, sendDiagnostics } from "./fakeEditor";
import { BETA } from "./viewerTexts";

const ready = async () => {
  await until(() => document.querySelector(".composer textarea"));
  await frames();
};

const paneAt = (n: number) => document.querySelectorAll<HTMLElement>(".pane")[n - 1] ?? null;

const textIn = (el: Element | null | undefined, text: string | RegExp) =>
  !!el &&
  (typeof text === "string" ? el.textContent?.includes(text) : text.test(el.textContent ?? ""));

const shown = (text: string | RegExp, root: () => Element | null = () => document.body) =>
  until(() => textIn(root(), text));

const buttonIn = (root: Element | null, text: string) =>
  [...(root?.querySelectorAll<HTMLButtonElement>("button") ?? [])].find(
    (b) => b.textContent?.trim() === text,
  );

type Held = { cmTile?: { root?: { view?: EditorView } } };

// The library keeps its view on the content element; reading it there keeps the library lazy.
export const viewOf = (dom: HTMLElement) =>
  (dom.querySelector(".cm-content") as (HTMLElement & Held) | null)?.cmTile?.root?.view ?? null;

// Opens the next picked file in pane `n` and turns on editing, as File → Open File… then Edit.
async function edit(n = 1): Promise<EditorView> {
  if (n > 1) await emit("menu-action", `focusPane${n}`);
  await emit("menu-action", "openFile");
  (await until(() => buttonIn(paneAt(n), "Edit"))).click();
  const dom = await until(() => paneAt(n)?.querySelector<HTMLElement>(".cm-editor"));
  await until(() => paneAt(n)?.querySelector(".editor-strip"));
  const view = await until(() => viewOf(dom));
  await frames();
  return view;
}

const lineAt = (view: EditorView, n: number) => view.state.doc.line(n);

export function retype(view: EditorView, n: number, text: string) {
  const line = lineAt(view, n);
  view.dispatch({
    changes: { from: line.from, to: line.to, insert: text },
    userEvent: "input.type",
  });
}

function select(view: EditorView, n: number, word: string, length = word.length) {
  const line = lineAt(view, n);
  const from = line.from + line.text.indexOf(word);
  view.focus();
  view.dispatch({ selection: { anchor: from, head: from + length }, scrollIntoView: true });
}

// Two lines that differ from the file, between lines git marks.
function unsaved(view: EditorView) {
  retype(view, 7, "/** Runs `task` until it succeeds, waiting longer after each failed try. */");
  retype(view, 9, "  let last: unknown = undefined;");
}

export const press = (view: EditorView, key: string, code: string, mod = true) => {
  const mac = currentPlatform() === "mac";
  view.contentDOM.dispatchEvent(
    new KeyboardEvent("keydown", {
      key,
      code,
      bubbles: true,
      cancelable: true,
      metaKey: mod && mac,
      ctrlKey: !mod || !mac,
    }),
  );
};

const radio = (label: RegExp) =>
  [...document.querySelectorAll("label")]
    .find((l) => label.test(l.textContent ?? ""))
    ?.querySelector("input");

export const EDITOR_STEPS: Record<EditorState, () => Promise<void>> = {
  editor: async () => {
    await ready();
    const view = await edit();
    unsaved(view);
    select(view, 11, "options.attempts");
  },
  "editor-conflict": async () => {
    await ready();
    const view = await edit();
    unsaved(view);
    await changeOnDisk(BETA_PATH, BETA.now.replace("attempts: 5", "attempts: 8"));
    (
      await until(() => buttonIn(document.querySelector(".editor-bar"), "Show changes"), 8000)
    ).click();
    await until(() =>
      document.querySelector(".editor-compare .changes-hunk, .editor-compare table"),
    );
  },
  "editor-read-only": async () => {
    await ready();
    await edit();
    await shown("editing is off", () => paneAt(1));
    await edit(2);
    await shown("opens read-only", () => paneAt(2));
  },
  "editor-language": async () => {
    await ready();
    const view = await edit();
    await until(() => document.querySelector(".lsp-item"));
    await sendDiagnostics();
    await shown("1 error, 1 warning", () => document.querySelector(".editor-strip-row"));
    select(view, 10, "delayMs", 0);
    press(view, "i", "KeyI");
    await until(() => document.querySelector(".lsp-hover"));
    press(view, " ", "Space", false);
    await until(() => document.querySelector(".cm-tooltip-autocomplete"));
  },
  "editor-consent": async () => {
    await ready();
    await edit();
    await until(() => document.querySelector(".lsp-bar"));
    await edit(2);
    await shown("Indexing 40%", () => paneAt(2));
  },
  "editor-unsaved": async () => {
    await ready();
    unsaved(await edit());
    const gamma = await edit(2);
    retype(gamma, 3, "export async function fetchPage(url: string, tries = 3): Promise<string> {");
    retype(gamma, 6, "    if (!answer.ok) throw new Error(`status ${answer.status} for ${url}`);");
    await frames();
    await emit("editor://quit-requested");
    await until(() => document.querySelector('[role="alertdialog"]'));
  },
  files: async () => {
    await ready();
    unsaved(await edit());
    await click("Files");
    const tree = await until(() => document.querySelector('[role="tree"][aria-label="Files"]'));
    for (const name of ["src", "docs"]) {
      const row = await until(() =>
        [...tree.querySelectorAll<HTMLElement>('[role="treeitem"]')].find((r) =>
          r.getAttribute("aria-label")?.startsWith(`${name},`),
        ),
      );
      row.querySelector<HTMLElement>("[data-twisty]")?.click();
    }
    await until(() => tree.querySelector('[aria-label="beta.ts, M modified, not saved"]'));
  },
  "quick-open": async () => {
    await ready();
    await emit("menu-action", "quickOpen");
    const box = await until(() =>
      document.querySelector<HTMLInputElement>('[role="dialog"][aria-label="Quick open"] input'),
    );
    typeInto(box, "bet");
    await shown("5 files", () => document.querySelector('[aria-label="Quick open"]'));
  },
  search: async () => {
    await ready();
    await click("Search");
    const box = await until(() =>
      document.querySelector<HTMLInputElement>('.search input[type="search"]'),
    );
    box.focus();
    typeInto(box, "retry");
    await shown("Showing the first 2,000 matches", () => document.querySelector(".search"));
  },
  "changes-staged": async () => {
    await ready();
    await click("Changes");
    (await until(() => radio(/^Staged/))).click();
    await shown("# Retry guide", () => document.querySelector(".changes"));
  },
  "language-settings": async () => {
    await ready();
    (await until(() => button("Settings"))).click();
    const head = await until(() =>
      [...document.querySelectorAll("h3")].find((h) => h.textContent === "Language servers"),
    );
    await shown("Not found", () => head.parentElement);
    head.scrollIntoView({ block: "start" });
  },
};
