import { emit } from "@tauri-apps/api/event";
import type { PlanLimit } from "../agent-types";
import { button, click, frames, until } from "./drive";
import { sendAgentEvent } from "./fake";
import {
  demoView,
  type ExtraState,
  lowLimits,
  NOTIFY_SHELL,
  PLAN_ACCESS,
  reachedLimits,
} from "./release11Extra";
import { pickWhere } from "./release131Chooser";

const paneAt = (n: number) => document.querySelectorAll<HTMLElement>(".pane")[n] ?? null;

const tabIn = (n: number, text: string) =>
  [...(paneAt(n)?.querySelectorAll<HTMLElement>('[role="tab"]') ?? [])].find((t) =>
    t.textContent?.includes(text),
  ) ?? null;

const section = (title: string) =>
  [...document.querySelectorAll<HTMLElement>(".settings-section")].find(
    (s) => s.querySelector("h3")?.textContent === title,
  ) ?? null;

// The app listens for events after its first paint; a lost event is sent again.
async function sendUntil(send: () => Promise<unknown>, seen: () => boolean) {
  for (let n = 0; n < 20 && !seen(); n++) {
    await send();
    await new Promise((r) => setTimeout(r, 250));
  }
  await until(seen);
}

async function openSettings(title: string) {
  await click("Settings");
  const found = await until(() => section(title));
  found.scrollIntoView({ block: "start" });
  return found;
}

const lineIn = (n: number) =>
  paneAt(n)?.querySelector<HTMLButtonElement>("button.plan-limits-line") ?? null;

async function planLimits() {
  await until(() => document.querySelectorAll(".composer textarea").length === 2);
  await frames();
  if (demoView() === "connections") {
    const rows = await openSettings("Connections");
    await until(() => rows.querySelectorAll(".plan-limits-row").length >= 4);
    return;
  }
  const now = Date.now();
  const send = (name: string, limits: PlanLimit[]) => async () => {
    await sendAgentEvent(`demo-${name}`, PLAN_ACCESS, 100);
    await sendAgentEvent(`demo-${name}`, { kind: "planLimits", limits }, 101);
  };
  await sendUntil(send("cobalt", lowLimits(now)), () => Boolean(lineIn(0)));
  await sendUntil(send("meridian", reachedLimits(now)), () => Boolean(lineIn(1)));
  (await until(() => lineIn(1))).click();
  await until(() => document.querySelector(".plan-limits-popover"));
}

async function accountSignIn() {
  if (demoView() === "first-run") {
    await until(() => document.querySelector(".agent-sign-in .account-choices button"));
    return;
  }
  await until(() => document.querySelector(".composer textarea"));
  const rows = await openSettings("Connections");
  await until(
    () => rows.querySelector(".account-routed") && rows.querySelector(".profile-default"),
  );
  await click("Sign in…");
  await pickWhere();
  const dialog = await until(() =>
    document.querySelector<HTMLElement>('[role="dialog"] .account-choices'),
  );
  (await until(() => dialog.querySelector<HTMLButtonElement>("button"))).click();
  await until(() => button("Open the page again"));
}

async function terminalNotify() {
  if (demoView() === "settings") {
    const notify = await openSettings("Notifications");
    const box = await until(() =>
      [...notify.querySelectorAll<HTMLLabelElement>("label")]
        .find((l) => l.textContent?.includes("agent sessions in terminals"))
        ?.querySelector("input"),
    );
    box.click();
    await until(() => document.querySelector('section[aria-label="Review the change"] .diff-line'));
    return;
  }
  (await until(() => button("Open a terminal in this folder"))).click();
  await until(() => tabIn(0, "Terminal — granite")?.getAttribute("aria-selected") === "true");
  await until(() => paneAt(0)?.querySelector(".xterm-rows")?.textContent?.includes("you@demo"));
  (
    await until(() =>
      [...(paneAt(0)?.querySelectorAll<HTMLElement>('[role="tab"]') ?? [])].find(
        (t) => t.textContent?.includes("granite") && !t.textContent.includes("Terminal"),
      ),
    )
  ).click();
  await sendUntil(
    () => emit("terminal-attention", { tab: NOTIFY_SHELL, kind: "waiting" }),
    () => Boolean(tabIn(0, "Terminal — granite")?.textContent?.includes("Needs you")),
  );
  await until(() => document.querySelector(".status-attention"));
}

export const EXTRA_STEPS: Record<ExtraState, () => Promise<void>> = {
  "p10-plan-limits": planLimits,
  "p10-account-sign-in": accountSignIn,
  "p10-terminal-notify": terminalNotify,
};
