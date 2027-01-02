import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ProfilesPanel } from "../../src/profiles/ProfilesPanel";
import { account, owner, resetAccount } from "../p10-account/helpers";
import { mocks, resetApi } from "../workspace/helpers";
import {
  CODEX,
  CODEX_ONE,
  CODEX_TWO,
  calls,
  findAgentField,
  INHERIT,
  KIMI,
  KIMI_ONE,
  mountsWhere,
  NAMES,
  NOT_HERE,
  newForm,
  OPENCODE,
  OWN_FORM_LINE,
  precedes,
  resetRows,
  rowButton,
  rowOf,
  SUBSCRIPTION,
  settle,
  shared,
  shownFor,
  text,
  VIBE,
} from "./fixtures";

vi.mock("../../src/api", async () => (await import("./fixtures")).apiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./fixtures")).accountMock());
vi.mock("../../src/profiles/AccountSignIn", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  default: (await import("./fixtures")).FakeSignIn,
}));
vi.mock("../../src/chat/planLimits/PlanLimitsSlot", async (importOriginal) => {
  const f = await import("./fixtures");
  return {
    ...(await importOriginal<Record<string, unknown>>()),
    PlanLimitsSlot: f.FakePlanLimits,
    default: f.FakePlanLimits,
  };
});

await import("../../src/api");
await import("../../src/profiles/accountApi");

beforeEach(() => {
  resetApi();
  resetAccount();
  localStorage.clear();
  resetRows();
  vi.spyOn(window, "confirm").mockReturnValue(true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const panel = async () => {
  render(<ProfilesPanel />);
  await screen.findAllByRole("button", { name: INHERIT.name });
  await settle();
};

const makeDefaultFor = (name: string) =>
  screen.queryAllByRole("button", { name: /Make default/ }).find((b) => {
    const by = b.getAttribute("aria-describedby");
    const described = by ? document.getElementById(by)?.textContent : null;
    return (
      owner(b, NAMES) === name ||
      described === name ||
      (b.getAttribute("aria-label") ?? "").includes(name)
    );
  });

const defaultMarks = (root: HTMLElement) =>
  within(root)
    .queryAllByText(/^Default$/)
    .filter((el) => el.tagName !== "OPTION" && !el.closest("select"));

// A group's own text, without any form or select the same container holds.
const ownText = (el: Element) => {
  const copy = el.cloneNode(true) as Element;
  for (const inner of Array.from(copy.querySelectorAll("form, select"))) inner.remove();
  return (copy.textContent ?? "").replace(/\s+/g, " ");
};

const otherAgents = (): HTMLElement | null => {
  for (const role of ["group", "region", "list"] as const) {
    const named = screen.queryAllByRole(role, { name: "Other agents" })[0];
    if (named) return named;
  }
  const heading =
    screen.queryAllByRole("heading", { name: "Other agents" })[0] ??
    screen.queryAllByText("Other agents").find((el) => !el.closest("form, select"));
  if (!heading) return null;
  return (heading.closest("section, fieldset, [role=group]") ??
    heading.parentElement) as HTMLElement;
};

test("the_list_names_the_agent", async () => {
  await panel();
  for (const [name, agent] of [
    [CODEX_ONE.name, "codex-acp"],
    [CODEX_TWO.name, "codex-acp"],
    [KIMI_ONE.name, "kimi"],
  ]) {
    await waitFor(() => {
      const row = ownText(rowOf(name));
      expect(row.indexOf(name)).toBeGreaterThanOrEqual(0);
      expect(row.indexOf(agent, row.indexOf(name) + name.length)).toBeGreaterThan(0);
    });
  }
  expect(ownText(rowOf(SUBSCRIPTION.name))).not.toMatch(/codex-acp|kimi/);
});

test("an_agent_connection_has_no_make_default", async () => {
  await panel();
  await shownFor(SUBSCRIPTION.name, () => makeDefaultFor(SUBSCRIPTION.name));
  for (const name of [CODEX_ONE.name, CODEX_TWO.name, KIMI_ONE.name]) {
    expect(makeDefaultFor(name)).toBeUndefined();
    expect(within(rowOf(name)).queryAllByRole("button", { name: /Make default/ })).toEqual([]);
    expect(defaultMarks(rowOf(name))).toEqual([]);
  }
  cleanup();

  account.profilesDefaultGet.mockResolvedValue(CODEX_ONE.id);
  await panel();
  await waitFor(() => expect(account.profilesDefaultGet).toHaveBeenCalled());
  await settle();
  expect(defaultMarks(rowOf(CODEX_ONE.name))).toEqual([]);
  expect(makeDefaultFor(CODEX_ONE.name)).toBeUndefined();
});

test("an_agent_connection_has_no_plan_limits", async () => {
  await panel();
  await shownFor(SUBSCRIPTION.name, () =>
    document.querySelector(`[data-plan-limits="${SUBSCRIPTION.id}"]`),
  );
  await act(async () => {
    fireEvent.click(rowButton(CODEX_ONE.name));
  });
  await settle();
  for (const id of [CODEX_ONE.id, CODEX_TWO.id, KIMI_ONE.id]) {
    expect(document.querySelector(`[data-plan-limits="${id}"]`)).toBeNull();
  }
});

const deleteCalls = (id: string) =>
  calls.filter(([name, ...args]) => /delete|remove/i.test(name) && args[0] === id);

test("a_connection_not_on_this_system_shows_the_line_and_delete", async () => {
  await panel();
  await waitFor(() => expect(ownText(rowOf(KIMI_ONE.name))).toContain(NOT_HERE));
  const row = rowOf(KIMI_ONE.name);
  expect(mountsWhere({ connection: KIMI_ONE.id })).toEqual([]);
  expect(makeDefaultFor(KIMI_ONE.name)).toBeUndefined();
  const name = rowButton(KIMI_ONE.name);
  const others = within(row)
    .getAllByRole("button")
    .filter((b) => b !== name);
  expect(others.length).toBeGreaterThan(0);
  for (const b of others) expect(b).toHaveAccessibleName(/^Delete/);
  expect(ownText(rowOf(CODEX_ONE.name))).not.toContain(NOT_HERE);

  await act(async () => {
    fireEvent.click(others[0]);
  });
  // A second question in the page, if there is one, is answered yes.
  for (let i = 0; i < 2 && deleteCalls(KIMI_ONE.id).length === 0; i++) {
    await settle();
    const confirm = screen
      .queryAllByRole("button", { name: /^(Delete|Yes|Remove)/ })
      .find((b) => b !== others[0] && b.isConnected);
    if (confirm) {
      await act(async () => {
        fireEvent.click(confirm);
      });
    }
  }
  await waitFor(() => expect(deleteCalls(KIMI_ONE.id).length).toBeGreaterThan(0));
  expect(calls.filter(([n, id]) => /signOut/i.test(n) && id === KIMI_ONE.id)).toEqual([]);
  expect(calls.filter(([n, id]) => /delete|remove/i.test(n) && id !== KIMI_ONE.id)).toEqual([]);
  expect(mocks.profileSave).not.toHaveBeenCalled();
});

const agentChosen = async (command: string) => {
  const form = await newForm();
  const select = await findAgentField(form);
  await waitFor(() =>
    expect(select.selectedOptions[0]?.textContent?.trim().startsWith(`${command},`)).toBe(true),
  );
  return form;
};

test("own_rows_form_their_group", async () => {
  await panel();
  const group = await waitFor(() => {
    const g = otherAgents();
    if (!g) throw new Error("no Other agents group");
    return g;
  });
  await waitFor(() => expect(mountsWhere({ place: "row", own: "gemini" }, group)).toHaveLength(1));
  expect(mountsWhere({ place: "row", own: "copilot" }, group)).toHaveLength(1);
  const own = ownText(group);
  expect(own.indexOf("gemini")).toBeGreaterThanOrEqual(0);
  expect(own.indexOf("gemini")).toBeLessThan(own.indexOf("copilot"));
  for (const gone of [VIBE, OPENCODE, KIMI, CODEX]) expect(own).not.toContain(gone.command);
  expect(mountsWhere({ own: "vibe-acp" })).toEqual([]);
  expect(mountsWhere({ own: "opencode" })).toEqual([]);
  expect(precedes(rowButton(KIMI_ONE.name), group)).toBe(true);
});

test("a_folder_row_without_a_connection_is_in_the_group", async () => {
  mocks.profilesList.mockResolvedValue([INHERIT, SUBSCRIPTION]);
  await panel();
  const group = await waitFor(() => {
    const g = otherAgents();
    if (!g || !ownText(g).includes("codex-acp: a folder of its own")) throw new Error("not yet");
    return g;
  });
  const own = ownText(group);
  expect(own.indexOf("codex-acp")).toBeLessThan(own.indexOf("gemini"));
  const open = within(group).getByRole("button", { name: /^New connection/ });
  await act(async () => {
    fireEvent.click(open);
  });
  await agentChosen("codex-acp");
  cleanup();

  resetRows();
  await panel();
  const withConnections = await waitFor(() => {
    const g = otherAgents();
    if (!g) throw new Error("no Other agents group");
    return g;
  });
  expect(ownText(withConnections)).not.toContain("codex-acp");
  expect(within(withConnections).queryAllByRole("button", { name: /^New connection/ })).toEqual([]);
});

test("no_other_agent_no_group", async () => {
  resetRows([CODEX, OPENCODE, VIBE, KIMI]);
  await panel();
  await waitFor(() => expect(calls.some(([n]) => n === "agentsAccountRows")).toBe(true));
  await settle();
  expect(otherAgents()).toBeNull();
  cleanup();

  resetRows([]);
  await panel();
  await settle();
  expect(otherAgents()).toBeNull();
  expect(text()).not.toContain("Other agents");
});

const openFrom = async (connection: string, agent: string) => {
  shared.agent.next = agent;
  const button = screen.getByRole("button", { name: `Fake new connection from ${connection}` });
  await act(async () => {
    fireEvent.click(button);
  });
};

test("each_row_s_sign_in_is_its_own", async () => {
  await panel();
  for (const p of [INHERIT, SUBSCRIPTION, CODEX_ONE, CODEX_TWO]) {
    const mount = await shownFor(p.name, () => mountsWhere({ place: "row", connection: p.id })[0]);
    expect(mount.own).toBe("");
    expect(mount.new).toBe("yes");
    expect(mountsWhere({ connection: p.id }).filter((m) => m.place === "row")).toHaveLength(1);
  }
  for (const id of ["gemini", "copilot"]) {
    await waitFor(() => expect(mountsWhere({ place: "row", own: id })).toHaveLength(1));
    expect(mountsWhere({ place: "row", own: id })[0].connection).toBe("");
  }

  cleanup();

  await panel();
  await shownFor(CODEX_ONE.name, () => mountsWhere({ place: "row", connection: CODEX_ONE.id })[0]);
  await openFrom(CODEX_ONE.id, "codex-acp");
  await agentChosen("codex-acp");
  cleanup();

  await panel();
  await shownFor(
    SUBSCRIPTION.name,
    () => mountsWhere({ place: "row", connection: SUBSCRIPTION.id })[0],
  );
  await openFrom(SUBSCRIPTION.id, "copilot");
  const form = await agentChosen("copilot");
  await waitFor(() => expect(text(form)).toContain(OWN_FORM_LINE));
});

test("sign_in_somewhere_else_is_always_there", async () => {
  await panel();
  const list = await waitFor(() => {
    const found = document.querySelectorAll<HTMLElement>('[data-fake-sign-in][data-place="list"]');
    expect(found).toHaveLength(1);
    return found[0];
  });
  expect(mountsWhere({ place: "list" })[0]).toMatchObject({ connection: "", own: "", new: "yes" });
  for (const p of [INHERIT, SUBSCRIPTION, CODEX_ONE, CODEX_TWO, KIMI_ONE]) {
    expect(precedes(rowButton(p.name), list)).toBe(true);
  }
  expect(list.closest("form")).toBeNull();
  cleanup();

  resetRows([]);
  mocks.profilesList.mockResolvedValue([INHERIT]);
  await panel();
  await waitFor(() => expect(mountsWhere({ place: "list" })).toHaveLength(1));
  expect(mountsWhere({ place: "list" })[0]).toMatchObject({ connection: "", own: "", new: "yes" });
  cleanup();

  resetRows();
  await panel();
  await waitFor(() => expect(mountsWhere({ place: "list" })).toHaveLength(1));
  await openFrom("list", "gemini");
  await agentChosen("gemini");
});
