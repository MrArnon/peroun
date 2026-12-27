import type { AgentScene } from "./agents";
import { button, click, frames, until } from "./drive";
import { sendAgentEvent } from "./fake";

const paneAt = (n: number) => document.querySelectorAll<HTMLElement>(".pane")[n - 1] ?? null;

const labelled = (root: Element | null, label: string) =>
  root?.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? null;

const pillIn = (n: number, text: string) =>
  [...(paneAt(n)?.querySelectorAll<HTMLButtonElement>(".composer button") ?? [])].find(
    (b) => b.getAttribute("aria-label") === text || b.textContent?.trim() === text,
  ) ?? null;

const buttonIn = (root: Element, text: string) =>
  [...root.querySelectorAll<HTMLButtonElement>("button:enabled")].find(
    (b) => b.textContent?.trim() === text,
  );

export const AGENT_STEPS: Record<AgentScene, () => Promise<void>> = {
  "agent-turn": async () => {},
  "agent-plan": async () => {},
  "agent-permission": async () => {},
  "agent-sign-in": async () => {},
  // Opening one menu closes the other, so the mode list is shot as an interaction.
  "agent-options": async () => (await until(() => pillIn(1, "Options"))).click(),
  "new-session-agent": () => click("New session"),
  "agent-sessions": async () => {
    (await until(() => labelled(document.body, "Tidy the retry helper"))).click();
    await until(() => button("Resume"));
  },
  "agent-settings": async () => {
    await click("Settings");
    const row = await until(() =>
      [...document.querySelectorAll<HTMLElement>(".agent-settings .agent-row")].find((r) =>
        r.textContent?.includes("Found at"),
      ),
    );
    (await until(() => buttonIn(row, "Check"))).click();
    await until(() => row.querySelector(".agent-description"));
    row.closest(".agent-settings")?.scrollIntoView({ block: "start" });
  },
  "agent-error": async () => {
    await until(() => button("Show output"));
    await sendAgentEvent("demo-alpha", { kind: "closed", reason: "The agent exited." }, 50);
    await frames();
    await click("Show output");
  },
};
