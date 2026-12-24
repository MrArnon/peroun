import React from "react";
import ReactDOM from "react-dom/client";
import App from "../App";
import { setThemeChoice } from "../theme";
import { saveLayout } from "../workspace/store";
import { DemoIndex } from "./DemoIndex";
import { installFake, sendAgentEvent } from "./fake";
import { DEMO_STATES, type DemoState, sceneFor } from "./scenes";

const params = new URLSearchParams(window.location.search);
const theme = params.get("theme");
const state = DEMO_STATES.find((s) => s.id === params.get("state"))?.id;

async function until<T>(find: () => T | null | undefined, ms = 5000): Promise<T> {
  const end = performance.now() + ms;
  for (;;) {
    const found = find();
    if (found) return found;
    if (performance.now() > end) throw new Error("demo: the expected element never appeared");
    await new Promise((r) => setTimeout(r, 20));
  }
}

const button = (name: string) =>
  [...document.querySelectorAll<HTMLButtonElement>("button")].find(
    (b) => b.getAttribute("aria-label") === name || b.textContent?.trim() === name,
  );

function typeInto(input: HTMLInputElement | HTMLTextAreaElement, value: string) {
  const proto = input instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
  Object.getOwnPropertyDescriptor(proto.prototype, "value")?.set?.call(input, value);
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

const click = async (name: string) => (await until(() => button(name))).click();

// Steps that bring the rendered app to the state, as a user would.
const STEPS: Partial<Record<DemoState, () => Promise<void>>> = {
  settings: async () => (await until(() => button("Settings"))).click(),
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

for (const key of Object.keys(localStorage)) {
  if (key.startsWith("peroun.")) localStorage.removeItem(key);
}
const scene = sceneFor(state ?? "empty", Date.now());
for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
saveLayout(scene.layout);
installFake(scene);
setThemeChoice(theme === "light" || theme === "dark" ? theme : "system");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{state ? <App /> : <DemoIndex />}</React.StrictMode>,
);

if (state) {
  STEPS[state]?.().catch((e: unknown) => console.error(e));
}
