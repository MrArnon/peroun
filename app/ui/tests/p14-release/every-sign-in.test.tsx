import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { CHOOSER, chooseWhere, SIGN_IN } from "../helpers/chooser";
import { formNamed, rowButton } from "../p14-connections/fixtures";
import { account, E, flush, P, R, starting } from "../p14-sign-in/harness";
import {
  chooseAgentIn,
  newSession,
  push,
  renderApp,
  renderPanel,
  setProfileIn,
  setUp,
  start,
} from "./world";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../p14-connections/fixtures")).apiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p14-sign-in/harness")).accountApiMock(),
);
vi.mock("../../src/agents/agentsApi", async () =>
  (await import("../p14-sign-in/harness")).agentsApiMock(),
);

await import("../../src/api");
await import("../../src/profiles/accountApi");

vi.setConfig({ testTimeout: 30_000 });

const WORLD = {
  profiles: [P.inherit, P.sub, P.org, P.one, P.two],
  rows: [R.codex, R.copilot, R.gemini, R.opencode, R.kimi],
};

afterEach(async () => {
  await flush();
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const dialogShown = () => screen.findByRole("dialog", { name: CHOOSER });

// Presses a Sign in, checks the chooser opens on the expected entry, and closes it again.
const opensOn = async (where: string, button: HTMLElement, expected: string, back = true) => {
  button.focus();
  await act(async () => {
    fireEvent.click(button);
  });
  const dialog = await dialogShown();
  await waitFor(
    () => {
      const at = within(dialog).getByRole("button", { name: starting(expected) });
      expect(document.activeElement, where).toBe(at);
    },
    { timeout: 3000 },
  );
  expect(screen.getAllByRole("dialog"), where).toHaveLength(1);
  await act(async () => {
    fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
  });
  await waitFor(() => expect(screen.queryByRole("dialog", { name: CHOOSER })).toBeNull());
  if (back) await waitFor(() => expect(document.activeElement, where).toBe(button));
};

const rowSignIn = (name: string) => {
  const item = rowButton(name).closest("li") as HTMLElement;
  return within(item).getByRole("button", { name: SIGN_IN });
};

const ownSignIn = (command: string) => {
  const group = screen.getByRole("region", { name: "Other agents" });
  const item = within(group)
    .getAllByRole("listitem")
    .find((li) => li.querySelector("code")?.textContent === command) as HTMLElement;
  return within(item).getByRole("button", { name: SIGN_IN });
};

test("every_sign_in_leads_to_the_chooser", async () => {
  localStorage.clear();
  setUp(WORLD);
  await renderPanel();
  await waitFor(() => rowSignIn(P.inherit.name));
  await opensOn("the Use my settings row", rowSignIn(P.inherit.name), E.default);
  await opensOn("a connection's row", rowSignIn(P.org.name), E.org);
  await opensOn("an agent connection's row", rowSignIn(P.one.name), E.one);
  await waitFor(() => ownSignIn("copilot"));
  await opensOn("an own row", ownSignIn("copilot"), E.copilot);
  const elsewhere = await screen.findByRole("button", { name: "Sign in somewhere else…" });
  await opensOn("Sign in somewhere else…", elsewhere, E.default);

  await act(async () => {
    fireEvent.click(rowButton(P.one.name));
  });
  const form = await formNamed(P.one.name);
  const formSignIn = await waitFor(() => within(form).getByRole("button", { name: SIGN_IN }));
  await opensOn("the form", formSignIn, E.one);
  expect(account.accountSignIn).not.toHaveBeenCalled();
  expect(account.agentsOwnSignIn).not.toHaveBeenCalled();
  cleanup();

  // The start card: the default agent's first start offers "Sign in somewhere else…".
  setUp(WORLD);
  await renderApp();
  let dialog = await newSession();
  await chooseAgentIn(dialog, "");
  await start(dialog, 1);
  await push("key-fake-1", { kind: "authRequired", methods: [], account: "inherit" });
  let card = await screen.findByRole("region", { name: "Sign in to the agent" });
  await within(card).findByRole("button", { name: "Subscription account" });
  const somewhere = within(card).getByRole("button", { name: "Sign in somewhere else…" });
  await opensOn("the start card", somewhere, E.default);
  cleanup();

  // A session on an agent connection: its card opens the chooser on that connection.
  setUp(WORLD);
  await renderApp();
  dialog = await newSession();
  await chooseAgentIn(dialog, "codex-acp");
  await waitFor(() => within(dialog).getByRole("option", { name: P.one.name }));
  await setProfileIn(dialog, P.one.id);
  await start(dialog, 1);
  await push("key-fake-1", { kind: "authRequired", methods: [], account: P.one.id });
  card = await screen.findByRole("region", { name: "Sign in to the agent" });
  const cardSignIn = await waitFor(() => within(card).getByRole("button", { name: SIGN_IN }));
  await opensOn("a connection session's card", cardSignIn, E.one);
  await act(async () => {
    fireEvent.click(cardSignIn);
  });
  await chooseWhere();
  await waitFor(() => expect(account.accountSignInTerminal).toHaveBeenCalledTimes(1));
  expect(account.accountSignInTerminal.mock.calls[0][0]).toBe(P.one.id);
  await screen.findByRole("heading", { name: "Finish signing in in the terminal" });
});
