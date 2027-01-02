import { button, click, frames, typeInto, until } from "./drive";
import { sendAgentEvent } from "./fake";
import { dir } from "./parts";
import { demoView } from "./release11Extra";
import { FAKE_CODE, MCP_ROWS, type P11State } from "./release111";
import { pickWhere } from "./release131Chooser";

const section = (title: string) =>
  [...document.querySelectorAll<HTMLElement>(".settings-section")].find(
    (s) => s.querySelector("h3")?.textContent === title,
  ) ?? null;

async function openSettings(title: string) {
  await click("Settings");
  const found = await until(() => section(title));
  found.scrollIntoView({ block: "start" });
  return found;
}

const rowOf = (name: string) =>
  [...document.querySelectorAll<HTMLElement>(".profiles-panel li")].find((r) =>
    r.querySelector(".profile-item")?.textContent?.startsWith(name),
  ) ?? null;

const textOf = (b: HTMLElement) =>
  [...b.childNodes]
    .filter((n) => !(n instanceof HTMLElement && n.classList.contains("explorer-menu-mark")))
    .map((n) => n.textContent ?? "")
    .join("")
    .trim();

const buttonIn = (root: Element | null | undefined, name: string) =>
  [...(root?.querySelectorAll<HTMLButtonElement>("button") ?? [])].find(
    (b) => b.getAttribute("aria-label") === name || textOf(b) === name,
  ) ?? null;

const dialog = () => document.querySelector<HTMLElement>('[role="dialog"]');

async function waitingPanel() {
  await until(() => document.querySelector(".composer textarea"));
  await openSettings("Connections");
  (await until(() => buttonIn(rowOf("Use my settings"), "Sign in…"))).click();
  await pickWhere();
  (
    await until(() => buttonIn(dialog()?.querySelector(".account-choices"), "Subscription account"))
  ).click();
  await until(() => buttonIn(dialog(), "Open the page again"));
}

async function codePart() {
  await waitingPanel();
  (await until(() => dialog()?.querySelector<HTMLButtonElement>(".account-disclosure"))).click();
  await until(() => buttonIn(dialog(), "Copy address"));
  if (demoView() !== "refused") return;
  const field = await until(() =>
    dialog()?.querySelector<HTMLInputElement>(".sign-in-code input:enabled"),
  );
  typeInto(field, FAKE_CODE);
  field.form?.requestSubmit();
  await until(() => buttonIn(dialog(), "Start again"));
}

async function guide() {
  const region = await until(() =>
    document.querySelector<HTMLElement>('section[aria-label="Finish signing in"]'),
  );
  await until(() =>
    [...document.querySelectorAll('[role="tab"]')].some(
      (t) => t.getAttribute("aria-selected") === "true" && t.textContent?.includes("Sign in:"),
    ),
  );
  await until(() => document.querySelector(".pane .xterm-rows")?.textContent?.includes(">"));
  if (demoView() !== "no-login") await until(() => buttonIn(region, "Copy address"), 8000);
}

async function connections() {
  await until(() => document.querySelector(".composer textarea"));
  const panel = await openSettings("Connections");
  await until(() => rowOf("Use my settings")?.textContent?.includes("Signed in"));
  await until(() => rowOf("Fresh account")?.textContent?.includes("Not signed in"));
  const select = await until(() => panel.querySelector<HTMLSelectElement>(".profile-form select"));
  Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")?.set?.call(
    select,
    "account:subscription",
  );
  select.dispatchEvent(new Event("change", { bubbles: true }));
  await until(() =>
    [...panel.querySelectorAll(".settings-hint")].some((p) =>
      p.textContent?.startsWith("Signs in to the default agent"),
    ),
  );
}

const readyWith = (name: string, rows: typeof MCP_ROWS) =>
  sendAgentEvent(
    `demo-${name}`,
    {
      kind: "ready",
      agentSessionId: `demo-${name}`,
      model: "demo-medium",
      permissionMode: "auto",
      cwd: dir(name),
      mcpServers: rows.map(({ name, status }) => ({ name, status })),
      slashCommands: [],
    },
    100,
  );

async function mcpSignIn() {
  await until(() => document.querySelectorAll(".composer textarea").length === 2);
  await frames();
  await readyWith("kestrel", MCP_ROWS);
  await readyWith("lumen", [MCP_ROWS[0]]);
  const marker = await until(() =>
    [...document.querySelectorAll<HTMLButtonElement>("button")].find((b) =>
      b.getAttribute("aria-label")?.startsWith("Plugins and MCP:"),
    ),
  );
  marker.click();
  (await until(() => document.querySelector<HTMLElement>('[role="tab"][id$="-tab-mcp"]'))).click();
  const rows = await until(() => document.querySelector(".mcp-problems"));
  await until(() => rows.querySelectorAll(".mcp-problem").length === 2);
}

async function otherFolders() {
  if (demoView() === "settings") {
    await click("Settings");
    const hidden = await until(() => document.querySelector<HTMLElement>(".settings-hidden"));
    await until(() => buttonIn(hidden, "Show Other folders"));
    hidden.scrollIntoView({ block: "center" });
    return;
  }
  await until(() => button("Show all sessions of Other folders"));
}

async function firstStart() {
  await until(() => document.querySelector(".empty-history"));
  await until(() => document.body.textContent?.includes("0 sessions"));
}

const bar = () => document.querySelector<HTMLElement>('nav[aria-label="Activity"]');

async function openMenu() {
  const at = (await until(bar)).getBoundingClientRect();
  bar()?.dispatchEvent(
    new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
      clientX: at.left + at.width / 2,
      clientY: at.top + at.height / 2,
    }),
  );
  return until(() => document.querySelector<HTMLElement>('[role="menu"]'));
}

async function activityMenu() {
  for (const name of ["Search", "Agent configuration"]) {
    const menu = await openMenu();
    (await until(() => buttonIn(menu, name))).click();
    await until(() => !document.querySelector('[role="menu"]') && !button(name));
  }
  await openMenu();
}

export const P11_STEPS: Record<P11State, () => Promise<void>> = {
  "p11-sign-in-waiting": waitingPanel,
  "p11-sign-in-code": codePart,
  "p11-sign-in-guide": guide,
  "p11-connections": connections,
  "p11-mcp-sign-in": mcpSignIn,
  "p11-other-folders": otherFolders,
  "p11-first-start": firstStart,
  "p11-activity-menu": activityMenu,
};
