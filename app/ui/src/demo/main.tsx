import React from "react";
import ReactDOM from "react-dom/client";
import App from "../App";
import { setThemeChoice } from "../theme";
// After App, as the app's own entry loads it.
import "../ui/controls.css";
import { saveLayout } from "../workspace/store";
import { DemoIndex } from "./DemoIndex";
import { installFake } from "./fake";
import { DEMO_STATES, sceneFor } from "./scenes";
import { STEPS } from "./steps";

const params = new URLSearchParams(window.location.search);
const theme = params.get("theme");
const state = DEMO_STATES.find((s) => s.id === params.get("state"))?.id;

for (const key of Object.keys(localStorage)) {
  if (key.startsWith("peroun.")) localStorage.removeItem(key);
}
const scene = sceneFor(state ?? "empty", Date.now());
// Settings start folded; a scene shows them open unless it says otherwise or shows the default.
if (state !== "p13-settings-folded") localStorage.setItem("peroun.settingsFolded", "[]");
for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
saveLayout(scene.layout);
installFake(scene);
setThemeChoice(theme === "light" || theme === "dark" ? theme : "system");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{state ? <App /> : <DemoIndex />}</React.StrictMode>,
);

// The headless checks read this to know the scene's steps have run.
const ran = (outcome: "done" | "failed") => {
  document.documentElement.dataset.demoStep = outcome;
};
if (state) {
  (STEPS[state]?.() ?? Promise.resolve()).then(
    () => ran("done"),
    (e: unknown) => {
      console.error(e);
      ran("failed");
    },
  );
}
