import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as scm from "../../src/changes/scmApi";
import { repoChanged } from "../../src/workspace/repoSignal";
import {
  BRANCHES,
  CWD,
  FAILURES,
  filterField,
  mountReady,
  openBranchMenu,
  queryItem,
  repoStateCalls,
  resetAll,
} from "./support";

vi.mock("../../src/api");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/changes/scmApi");
vi.mock("../../src/workspace/repoSignal", { spy: true });

beforeEach(() => {
  resetAll();
  vi.mocked(repoChanged).mockClear();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const nameField = () => screen.getByRole("textbox", { name: /name/i }) as HTMLInputElement;

function submitName() {
  fireEvent.keyDown(nameField(), { key: "Enter", code: "Enter" });
  const create = screen.queryByRole("button", { name: /^Create( branch)?$/ });
  if (create && vi.mocked(scm.gitCreateBranch).mock.calls.length === 0) fireEvent.click(create);
}

test("branch_menu_lists_and_switches", async () => {
  resetAll({ branches: { ...BRANCHES, truncated: true } });
  await mountReady();
  await openBranchMenu("main");

  const main = queryItem(/^main\b/) as HTMLElement;
  expect(main).not.toBeNull();
  expect(main).toHaveAttribute("aria-checked", "true");
  const beta = queryItem(/fake-beta/) as HTMLElement;
  expect(beta).not.toBeNull();
  expect(beta.getAttribute("aria-checked")).not.toBe("true");
  expect(queryItem(/fake-gamma/)).not.toBeNull();
  expect(queryItem("Create branch…")).not.toBeNull();
  expect(screen.getByText("More branches than are listed")).toBeInTheDocument();

  fireEvent.change(filterField(), { target: { value: "gamm" } });
  await waitFor(() => expect(queryItem(/^main\b/)).toBeNull());
  expect(queryItem(/fake-beta/)).toBeNull();
  expect(queryItem(/fake-gamma/)).not.toBeNull();
  fireEvent.change(filterField(), { target: { value: "" } });
  await waitFor(() => expect(queryItem(/fake-beta/)).not.toBeNull());

  const before = repoStateCalls();
  fireEvent.click(queryItem(/fake-beta/) as HTMLElement);
  await waitFor(() =>
    expect(scm.gitSwitch).toHaveBeenCalledWith(CWD, "fake-beta", expect.any(String)),
  );
  expect(await screen.findByText("On fake-beta")).toBeInTheDocument();
  await waitFor(() => expect(repoStateCalls()).toBeGreaterThan(before));
  expect(repoChanged).toHaveBeenCalledWith(CWD);

  cleanup();
  resetAll({ branches: BRANCHES });
  await mountReady("k-short");
  await openBranchMenu("main");
  expect(screen.queryByText("More branches than are listed")).toBeNull();
});

test("create_branch_validates_inline", async () => {
  await mountReady();
  await openBranchMenu("main");
  fireEvent.click(queryItem("Create branch…") as HTMLElement);
  await screen.findByRole("textbox", { name: /name/i });

  const refusedByGit = ["bad..name", "has space", "-starts-with-dash"];
  for (const name of refusedByGit) expect(FAILURES.checkRefFormatBranch[name].exit).not.toBe(0);
  for (const name of [...refusedByGit, "fake\u0001name", "fake\tname"]) {
    fireEvent.change(nameField(), { target: { value: name } });
    await waitFor(() => expect(nameField()).toHaveAttribute("aria-invalid", "true"));
    submitName();
    await act(async () => {});
    expect(scm.gitCreateBranch).not.toHaveBeenCalled();
  }

  fireEvent.change(nameField(), { target: { value: "" } });
  submitName();
  await act(async () => {});
  expect(scm.gitCreateBranch).not.toHaveBeenCalled();

  expect(FAILURES.checkRefFormatBranch["feature/one"].exit).toBe(0);
  fireEvent.change(nameField(), { target: { value: "feature/one" } });
  await waitFor(() => expect(nameField().getAttribute("aria-invalid")).not.toBe("true"));
  const before = repoStateCalls();
  submitName();
  await waitFor(() =>
    expect(scm.gitCreateBranch).toHaveBeenCalledWith(CWD, "feature/one", expect.any(String)),
  );
  expect(scm.gitSwitch).not.toHaveBeenCalled();
  await waitFor(() => expect(repoStateCalls()).toBeGreaterThan(before));
  expect(repoChanged).toHaveBeenCalledWith(CWD);
});

test("remote_branches_are_listed", async () => {
  await mountReady();
  await openBranchMenu("main");
  const remote = screen.getByRole("group", { name: "Remote" });
  const item = queryItem(/fake-remote-only/, remote) as HTMLElement;
  expect(item).not.toBeNull();
  expect(within(remote).queryByText(/fake-beta/)).toBeNull();
  expect(queryItem(/^main\b/, remote)).toBeNull();

  fireEvent.click(item);
  await waitFor(() =>
    expect(scm.gitSwitch).toHaveBeenCalledWith(CWD, "origin/fake-remote-only", expect.any(String)),
  );
});
