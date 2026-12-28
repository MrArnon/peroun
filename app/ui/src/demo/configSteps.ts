import { INSTRUCTIONS_PATH, KEY_NAME } from "./configData";
import type { ConfigState } from "./configs";
import { byLabel, click, frames, typeInto, until } from "./drive";
import { press, retype, viewOf } from "./editorSteps";

const buttonIn = (root: Element | null | undefined, text: string) =>
  [...(root?.querySelectorAll<HTMLButtonElement>("button:enabled") ?? [])].find(
    (b) => b.textContent?.trim() === text,
  );

const sectionNamed = (title: string) =>
  [...document.querySelectorAll<HTMLElement>(".cfg-view section")].find(
    (s) => s.querySelector("h3")?.textContent?.trim() === title,
  );

async function openView(ready: string) {
  await until(() => document.querySelector(".composer textarea"));
  await click("Agent configuration");
  await until(() => document.querySelector(`.cfg-panel ${ready}`));
  await frames();
}

const pressOn = async (label: string) => (await until(() => byLabel<HTMLElement>(label))).click();

function choose(select: HTMLSelectElement, value: string) {
  Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")?.set?.call(select, value);
  select.dispatchEvent(new Event("change", { bubbles: true }));
}

async function openForm(section: string, level: string) {
  await openView(".cfg-levels");
  (await until(() => buttonIn(sectionNamed(section), "Edit"))).click();
  (await until(() => buttonIn(document.querySelector(".cfg-pick"), level))).click();
}

export const CONFIG_STEPS: Record<ConfigState, () => Promise<void>> = {
  "config-settings": () => openView(".cfg-levels"),
  "config-hooks": () => openView(".cfg-hooks"),
  "config-files": () => openView(".cfg-files"),
  "config-form": async () => {
    await openView(".cfg-levels");
    (await until(() => buttonIn(sectionNamed("Permissions"), "Edit"))).click();
    (await until(() => buttonIn(document.querySelector(".cfg-pick"), "Project"))).click();
    (await until(() => buttonIn(sectionNamed("Allow"), "Add rule"))).click();
    const field = await until(() =>
      sectionNamed("Allow")?.querySelector<HTMLInputElement>("input"),
    );
    typeInto(field, "Bash(npm run build)");
    await frames();
  },
  "config-review": async () => {
    await openView(".cfg-hooks");
    await pressOn("Hook runs: Project PostToolUse Edit|Write");
    await until(() => document.querySelector(".cfg-review"));
  },
  "config-run": async () => {
    await openView(".cfg-hooks");
    await pressOn("Test run hook: Project PreToolUse Bash");
    await until(() => document.querySelector(".cfg-hook-run textarea"));
    (await until(() => buttonIn(document.querySelector(".cfg-hook-run"), "Run"))).click();
    await until(() => document.querySelector(".cfg-hook-run .cfg-hook-out"));
  },
  "config-editor": async () => {
    await openView(".cfg-files");
    const row = await until(() =>
      [...document.querySelectorAll<HTMLElement>(".cfg-file")].find(
        (r) => r.dataset.key === INSTRUCTIONS_PATH,
      ),
    );
    row.querySelector<HTMLButtonElement>(".cfg-file-open")?.click();
    const dom = await until(() => document.querySelector<HTMLElement>(".pane .cm-editor"));
    await until(() => document.querySelector(".pane .editor-strip"));
    const view = await until(() => viewOf(dom));
    await frames();
    retype(view, 5, "- Ask before you add a dependency, and name the licence.");
    view.focus();
    press(view, "s", "KeyS");
    await until(() => document.querySelector(".cfg-review"));
  },
  "config-plugin-items": async () => {
    await openView(".cfg-files");
    await until(() => document.querySelector('.cfg-file[data-key$="/agents/linter.md"]'));
  },
  "config-imports": async () => {
    await openView(".cfg-files");
    await pressOn("Imports of INSTRUCTIONS.md");
    await pressOn("Files of changelog");
    await until(() => document.querySelectorAll(".cfg-children").length === 2);
    await frames();
  },
  "config-other-agents": async () => {
    await openView(".cfg-group");
    await pressOn("config.toml, User, demo-writer");
    await until(() => document.querySelector(".cfg-other-text"));
    await frames();
  },
  "config-run-session": async () => {
    await openView(".cfg-hooks");
    await pressOn("Test run hook: Project PreToolUse Bash");
    const select = await until(() =>
      document.querySelector<HTMLSelectElement>(".cfg-hook-run select"),
    );
    await until(() => select.querySelector('option[value="demo-alpha"]'));
    choose(select, "demo-alpha");
    await until(() =>
      document
        .querySelector<HTMLTextAreaElement>(".cfg-hook-run textarea")
        ?.value.includes("--fix"),
    );
    (await until(() => buttonIn(document.querySelector(".cfg-hook-run"), "Run"))).click();
    await until(() => document.querySelector(".cfg-hook-run .cfg-hook-out"));
  },
  "config-move-key": async () => {
    await openForm("Environment", "User");
    await pressOn(`Move to a connection profile: ${KEY_NAME}`);
    const field = await until(() => document.querySelector<HTMLInputElement>(".cfg-move input"));
    typeInto(field, "Demo key profile");
    await frames();
    await pressOn(`Review the move of ${KEY_NAME}`);
    await until(() => document.querySelector(".cfg-review"));
  },
  "config-deleted": async () => {
    await openView(".cfg-files");
    await click("Deleted files…");
    await until(() => document.querySelector('[aria-label="Deleted files"]'));
    await frames();
  },
  "config-notice": async () => {
    await until(() => document.querySelector(".composer textarea"));
    const row = await until(() =>
      [...document.querySelectorAll<HTMLButtonElement>("button")].find((b) =>
        b.getAttribute("aria-label")?.startsWith("alpha — "),
      ),
    );
    row.dispatchEvent(
      new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 60, clientY: 90 }),
    );
    await until(() => document.querySelector('[role="menu"]'));
  },
};
