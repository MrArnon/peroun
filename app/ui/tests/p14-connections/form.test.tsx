import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ProfilesPanel } from "../../src/profiles/ProfilesPanel";
import { account, resetAccount } from "../p10-account/helpers";
import { mocks, resetApi } from "../workspace/helpers";
import {
  agentField,
  CODEX,
  CODEX_ONE,
  COPILOT,
  COPILOT_WHY,
  chooseAgent,
  codeSpans,
  FOLDER_LINE,
  FOLDER_WHY,
  findAgentField,
  firstField,
  formNamed,
  GEMINI,
  groupsNamed,
  hintFor,
  joined,
  kindChoices,
  mountsWhere,
  newForm,
  OWN_FORM_LINE,
  OWN_LINE,
  optionFor,
  optionTexts,
  precedes,
  resetRows,
  rowButton,
  SAVE_FIRST,
  SCREEN_WHY,
  saveButton,
  settle,
  text,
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

// The mocks are made, and reset, on first import; made here, before a test sets its answers.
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
  const form = await newForm();
  await findAgentField(form);
  return form;
};

// Every option and radio the form offers.
const allChoices = (form: HTMLElement) => [
  ...Array.from(form.querySelectorAll("option")).map((o) => (o.textContent ?? "").trim()),
  ...within(form)
    .queryAllByRole("radio")
    .map((r) => r.getAttribute("aria-label") ?? r.closest("label")?.textContent?.trim() ?? ""),
];

const newProfileButton = () =>
  screen.getAllByRole("button", { name: "New profile" }).find((b) => !b.closest("form"));

test("the_agent_select_is_the_first_field", async () => {
  const form = await panel();
  const agent = await findAgentField(form);
  expect(firstField(form)).toBe(agent);
  expect(precedes(agent, within(form).getByLabelText(/^Name/))).toBe(true);
  expect(agent.selectedOptions[0]?.textContent?.trim()).toBe("Default agent");

  await act(async () => {
    fireEvent.click(rowButton(CODEX_ONE.name));
  });
  await formNamed(CODEX_ONE.name);
  await act(async () => {
    fireEvent.click(newProfileButton() as HTMLElement);
  });
  await waitFor(() => {
    const fresh = screen.getByRole("form", { name: "New profile" });
    expect(document.activeElement).toBe(agentField(fresh));
  });
});

test("another_agent_offers_one_kind", async () => {
  const form = await panel();
  expect(allChoices(form)).toContain("Subscription account (default agent)");
  await chooseAgent(form, CODEX.command);
  await waitFor(() => expect(kindChoices(form)).toEqual(["Subscription account"]));
  expect(allChoices(form).filter((c) => c.includes("(default agent)"))).toEqual([]);
  expect(within(form).getByLabelText(/^Name/)).toBeInTheDocument();
  expect(saveButton(form)).not.toBeNull();
  expect(form.querySelector('input[type="password"]')).toBeNull();
});

test("the_hint_names_the_command", async () => {
  const form = await panel();
  await chooseAgent(form, CODEX.command);
  await waitFor(() => expect(text(form)).toContain(hintFor("codex-acp")));
  expect(codeSpans(form)).toContain("codex-acp");
});

test("a_missing_companion_is_text_and_disabled", async () => {
  let form = await panel();
  let select = await findAgentField(form);
  expect(optionFor(select, "vibe-acp").disabled).toBe(true);
  for (const ready of [CODEX, GEMINI, COPILOT]) {
    expect(optionFor(select, ready.command).disabled).toBe(false);
  }
  await waitFor(() => expect(text(form)).toContain("vibe-acp: needs vibe"));
  expect(codeSpans(form)).toEqual(expect.arrayContaining(["vibe-acp", "vibe"]));
  cleanup();

  resetRows([{ ...CODEX, ready: false, missing: "codex" }, GEMINI]);
  form = await panel();
  select = await findAgentField(form);
  expect(optionFor(select, "codex-acp").disabled).toBe(true);
  expect(optionFor(select, "gemini").disabled).toBe(false);
  await waitFor(() => expect(text(form)).toContain("codex-acp: needs codex"));
  expect(codeSpans(form)).toEqual(expect.arrayContaining(["codex-acp", "codex"]));
});

test("reasons_describe_the_select", async () => {
  const form = await panel();
  const select = await findAgentField(form);
  const holder = await waitFor(() => {
    const ids = (select.getAttribute("aria-describedby") ?? "").split(/\s+/).filter(Boolean);
    const found = ids
      .map((id) => document.getElementById(id))
      .find((el) => el && text(el).includes("vibe-acp: needs vibe"));
    if (!found) throw new Error("no description holds the reasons");
    return found;
  });
  const list = holder.matches("ul, ol, [role=list]")
    ? holder
    : (holder.querySelector("ul, ol, [role=list]") as HTMLElement | null);
  expect(list).not.toBeNull();
  const items = Array.from((list as HTMLElement).querySelectorAll("li, [role=listitem]")).map(
    (li) => text(li).trim(),
  );
  expect(items).toEqual([
    "vibe-acp: needs vibe",
    "kimi: connections for this agent are not available on this system",
  ]);
  expect(text(holder)).not.toContain("opencode");
});

test("saving_sends_the_agent_kind", async () => {
  const form = await panel();
  await chooseAgent(form, CODEX.command);
  fireEvent.change(within(form).getByLabelText(/^Name/), {
    target: { value: "Fake codex three" },
  });
  await act(async () => {
    fireEvent.click(saveButton(form) as HTMLElement);
  });
  await waitFor(() => expect(mocks.profileSave).toHaveBeenCalledTimes(1));
  expect(mocks.profileSave.mock.calls[0][0]).toMatchObject({
    name: "Fake codex three",
    kind: { type: "agentAccount", agent: "codex-acp" },
  });
  expect(mocks.profileSave.mock.calls[0][1] || null).toBeNull();
  expect(account.accountSignIn).not.toHaveBeenCalled();
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
});

test("a_saved_agent_is_not_changed", async () => {
  await panel();
  await act(async () => {
    fireEvent.click(rowButton(CODEX_ONE.name));
  });
  const form = await formNamed(CODEX_ONE.name);
  expect(agentField(form)).toBeNull();
  await waitFor(() => expect(text(form)).toContain("codex-acp"));
  expect(kindChoices(form)).toEqual(["Subscription account"]);
  await act(async () => {
    fireEvent.click(saveButton(form) as HTMLElement);
  });
  await waitFor(() => expect(mocks.profileSave).toHaveBeenCalledTimes(1));
  expect(mocks.profileSave.mock.calls[0][0]).toMatchObject({
    id: CODEX_ONE.id,
    kind: { type: "agentAccount", agent: "codex-acp" },
  });
});

test("no_rows_keeps_todays_form", async () => {
  resetRows([]);
  render(<ProfilesPanel />);
  const form = await newForm();
  await settle();
  await settle();
  expect(agentField(form)).toBeNull();
  const name = within(form).getByLabelText(/^Name/);
  expect(firstField(form)).toBe(name);
  expect(allChoices(form)).toContain("Subscription account (default agent)");
  expect(text(form)).not.toMatch(/a folder of its own|its own sign-in/i);
  await act(async () => {
    fireEvent.click(newProfileButton() as HTMLElement);
  });
  await waitFor(() => {
    const fresh = screen.getByRole("form", { name: "New profile" });
    expect(document.activeElement).toBe(within(fresh).getByLabelText(/^Name/));
  });
});

test("each_option_names_its_kind", async () => {
  const form = await panel();
  const texts = optionTexts(await findAgentField(form));
  expect(texts.slice(0, 5)).toEqual([
    "Default agent",
    "codex-acp, a folder of its own",
    "gemini, its own sign-in, one account, in your own setup",
    "copilot, its own sign-in, one account, in your own setup",
    "vibe-acp, its own sign-in, one account, in your own setup",
  ]);
  expect(texts).toHaveLength(6);
  expect(texts[5]).toMatch(/^kimi\b/);
});

test("the_kind_line_says_why", async () => {
  const form = await panel();
  await chooseAgent(form, CODEX.command);
  await waitFor(() => expect(text(form)).toMatch(joined(FOLDER_LINE, FOLDER_WHY)));
  await chooseAgent(form, COPILOT.command);
  await waitFor(() => expect(text(form)).toMatch(joined(OWN_LINE, COPILOT_WHY)));
  expect(text(form)).not.toContain(FOLDER_WHY);
  await chooseAgent(form, GEMINI.command);
  await waitFor(() => expect(text(form)).toMatch(joined(OWN_LINE, SCREEN_WHY)));
  expect(text(form)).not.toContain(COPILOT_WHY);
});

test("an_own_agent_shows_no_other_fields", async () => {
  const form = await panel();
  await chooseAgent(form, COPILOT.command);
  await waitFor(() => expect(text(form)).toContain(OWN_FORM_LINE));
  expect(agentField(form)).not.toBeNull();
  expect(within(form).queryByLabelText(/^Name/)).toBeNull();
  expect(saveButton(form)).toBeNull();
  expect(kindChoices(form)).toBeNull();
  expect(groupsNamed(form, /Access|Models/)).toEqual([]);
  expect(form.querySelector('input[type="password"]')).toBeNull();
  expect(form.querySelectorAll("input:not([type=hidden]), textarea")).toHaveLength(0);
  await waitFor(() => expect(mountsWhere({ place: "form", own: "copilot" })).toHaveLength(1));
});

test("a_folder_agent_has_no_models", async () => {
  const form = await panel();
  await chooseAgent(form, CODEX.command);
  await waitFor(() => expect(kindChoices(form)).toEqual(["Subscription account"]));
  expect(groupsNamed(form, /Access|Models/)).toEqual([]);
  expect(within(form).queryByText(/^Models$/)).toBeNull();
  expect(within(form).queryByText(/^Access$/)).toBeNull();
  expect(within(form).getByLabelText(/^Name/)).toBeInTheDocument();
});

test("a_not_installed_row_is_not_in_the_form", async () => {
  const form = await panel();
  const texts = optionTexts(await findAgentField(form));
  expect(texts.filter((t) => /opencode/.test(t))).toEqual([]);
  await waitFor(() => expect(text(form)).toContain("vibe-acp: needs vibe"));
  expect(text(form)).not.toContain("opencode");
  expect(text(form)).not.toMatch(/not installed/i);
});

const focusOf = (m: { focus: string }) => (m.focus ? JSON.parse(m.focus) : null);

test("the_form_mounts_sign_in_on_its_agent", async () => {
  const form = await panel();
  const onDefault = await waitFor(() => {
    const found = mountsWhere({ place: "form" });
    expect(found).toHaveLength(1);
    return found[0];
  });
  expect(focusOf(onDefault)).toEqual({ to: "default" });
  expect(onDefault.connection).toBe("");
  expect(onDefault.own).toBe("");

  await chooseAgent(form, COPILOT.command);
  await waitFor(() => expect(mountsWhere({ place: "form", own: "copilot" })).toHaveLength(1));
  expect(mountsWhere({ place: "form" })).toHaveLength(1);
  expect(mountsWhere({ place: "form" })[0].connection).toBe("");

  await act(async () => {
    fireEvent.click(rowButton(CODEX_ONE.name));
  });
  await formNamed(CODEX_ONE.name);
  await waitFor(() =>
    expect(mountsWhere({ place: "form", connection: CODEX_ONE.id })).toHaveLength(1),
  );
  expect(mountsWhere({ place: "form" })).toHaveLength(1);
  expect(mountsWhere({ place: "form" })[0].own).toBe("");
});

test("an_unsaved_folder_agent_says_save_first", async () => {
  const form = await panel();
  await chooseAgent(form, CODEX.command);
  await waitFor(() => expect(text(form)).toContain(SAVE_FIRST));
  await settle();
  expect(mountsWhere({ place: "form" })).toEqual([]);

  await act(async () => {
    fireEvent.click(rowButton(CODEX_ONE.name));
  });
  const saved = await formNamed(CODEX_ONE.name);
  await waitFor(() =>
    expect(mountsWhere({ place: "form", connection: CODEX_ONE.id })).toHaveLength(1),
  );
  expect(text(saved)).not.toContain(SAVE_FIRST);
});
