import { click, until } from "./drive";

const connections = async () => {
  await until(() => document.querySelector(".composer textarea"));
  await click("Settings");
  const found = await until(() =>
    [...document.querySelectorAll<HTMLElement>(".settings-section")].find(
      (s) => s.querySelector("h3")?.textContent === "Connections",
    ),
  );
  found.scrollIntoView({ block: "start" });
  return found;
};

const buttonIn = (root: Element | null | undefined, name: string) =>
  [...(root?.querySelectorAll<HTMLButtonElement>("button") ?? [])].find(
    (b) => b.textContent?.trim() === name,
  ) ?? null;

const rowOf = (name: string) =>
  [...document.querySelectorAll<HTMLElement>(".profiles-panel li")]
    .reverse()
    .find((r) => r.querySelector(".profile-item")?.textContent?.startsWith(name)) ?? null;

/** Steps of the 1.3.1 scenes whose state Settings shows. */
export const R131_STEPS = {
  "p14-agent-connection": async () => {
    await connections();
    await until(() => rowOf("Second account"));
  },
  "p14-needs-codex": async () => {
    const list = await connections();
    (await until(() => buttonIn(list, "New profile"))).click();
    await until(() => document.querySelector(".profile-form select"));
  },
};
