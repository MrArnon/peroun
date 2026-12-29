import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

afterEach(() => vi.clearAllMocks());

type Wrapper = (...args: unknown[]) => Promise<unknown>;
type Module = Record<string, unknown>;

const MODULES: Record<string, () => Promise<Module>> = {
  scm: () => import("../../src/changes/scmApi"),
  editor: () => import("../../src/editor/editorApi"),
  agents: () => import("../../src/agents/agentsApi"),
  folders: () => import("../../src/workspace/sessionFoldersApi"),
  account: () => import("../../src/profiles/accountApi"),
  api: () => import("../../src/api"),
};

const wrapper = async (name: string, homes: string[]): Promise<Wrapper> => {
  for (const home of homes) {
    const module = await MODULES[home]?.();
    if (typeof module?.[name] === "function") return module[name] as Wrapper;
  }
  throw new Error(`${name} is not exported by ${homes.join(" or ")}`);
};

async function expectInvoke(
  homes: string[],
  name: string,
  args: unknown[],
  command: string,
  sent?: object,
) {
  const run = await wrapper(name, homes);
  tauri.invoke.mockReset().mockResolvedValue(null);
  await run(...args);
  expect(tauri.invoke, name).toHaveBeenCalledTimes(1);
  const [called, payload] = tauri.invoke.mock.calls[0] as [string, unknown];
  expect(called, name).toBe(command);
  if (sent === undefined) {
    expect(payload === undefined || JSON.stringify(payload) === "{}", `${name} sends nothing`).toBe(
      true,
    );
  } else {
    expect(payload, name).toStrictEqual(sent);
  }
}

const CWD = "/fake/work";
const ID = "0123456789abcdef";

test("new_wrappers_invoke_their_commands", async () => {
  const scm = ["scm"];
  for (const [name, command] of [
    ["gitStage", "git_stage"],
    ["gitUnstage", "git_unstage"],
    ["gitDiscard", "git_discard"],
  ] as const) {
    await expectInvoke(scm, name, [CWD, ["a.ts", "b/c.ts"]], command, {
      cwd: CWD,
      paths: ["a.ts", "b/c.ts"],
    });
  }
  for (const [name, command] of [
    ["gitStageHunk", "git_stage_hunk"],
    ["gitUnstageHunk", "git_unstage_hunk"],
    ["gitDiscardHunk", "git_discard_hunk"],
  ] as const) {
    await expectInvoke(scm, name, [CWD, "a.ts", 2, ID], command, {
      cwd: CWD,
      path: "a.ts",
      index: 2,
      hunkId: ID,
    });
  }
  await expectInvoke(scm, "gitRepoState", [CWD], "git_repo_state", { cwd: CWD });
  await expectInvoke(scm, "gitCommit", [CWD, "Fake message", true, "step-1"], "git_commit", {
    cwd: CWD,
    message: "Fake message",
    amend: true,
    stepId: "step-1",
  });
  await expectInvoke(scm, "gitBranches", [CWD], "git_branches", { cwd: CWD });
  for (const [name, command] of [
    ["gitSwitch", "git_switch"],
    ["gitCreateBranch", "git_create_branch"],
  ] as const) {
    await expectInvoke(scm, name, [CWD, "fake-branch", "step-2"], command, {
      cwd: CWD,
      name: "fake-branch",
      stepId: "step-2",
    });
  }
  for (const remote of ["origin", null]) {
    await expectInvoke(scm, "gitPush", [CWD, remote, "step-3"], "git_push", {
      cwd: CWD,
      remote,
      stepId: "step-3",
    });
  }
  await expectInvoke(scm, "gitPull", [CWD, "step-4"], "git_pull", { cwd: CWD, stepId: "step-4" });
  await expectInvoke(scm, "gitFetch", [CWD, "step-5"], "git_fetch", { cwd: CWD, stepId: "step-5" });
  await expectInvoke(scm, "gitStepCancel", ["step-5"], "git_step_cancel", { stepId: "step-5" });

  const editor = ["editor"];
  await expectInvoke(editor, "filesCreate", [CWD, "", "new.ts", "file"], "files_create", {
    cwd: CWD,
    rel: "",
    name: "new.ts",
    kind: "file",
  });
  await expectInvoke(editor, "filesRename", [CWD, "a.ts", "src/a.ts"], "files_rename", {
    cwd: CWD,
    from: "a.ts",
    to: "src/a.ts",
  });
  await expectInvoke(editor, "filesDelete", [CWD, "src"], "files_delete", { cwd: CWD, rel: "src" });
  await expectInvoke(
    editor,
    "editorSaveAs",
    ["fake-edit-1", "fake text\n", "lf", ["/fake/work/b.ts"]],
    "editor_save_as",
    { id: "fake-edit-1", text: "fake text\n", lineEnds: "lf", dirty: ["/fake/work/b.ts"] },
  );
});

test("new_wrappers_invoke_their_commands: sign-in, notices, folders and accounts", async () => {
  const agents = ["agents"];
  await expectInvoke(agents, "agentsAuthStatus", ["fake-agent", true], "agents_auth_status", {
    id: "fake-agent",
    check: true,
  });
  await expectInvoke(agents, "agentsSignIn", ["fake-agent", "fake-login"], "agents_sign_in", {
    id: "fake-agent",
    methodId: "fake-login",
  });
  await expectInvoke(
    agents,
    "agentsSignInTerminal",
    ["fake-agent", "fake-terminal"],
    "agents_sign_in_terminal",
    { id: "fake-agent", methodId: "fake-terminal" },
  );
  await expectInvoke(agents, "agentsSignOut", ["fake-agent"], "agents_sign_out", {
    id: "fake-agent",
  });
  await expectInvoke(
    ["agents", "api"],
    "agentSignInTerminal",
    ["k-fake-1", "fake-terminal"],
    "agent_sign_in_terminal",
    { key: "k-fake-1", methodId: "fake-terminal" },
  );
  await expectInvoke(agents, "notifyHooksPreview", [true], "notify_hooks_preview", { on: true });
  await expectInvoke(agents, "notifyHooksApply", ["fake-preview-1"], "notify_hooks_apply", {
    previewId: "fake-preview-1",
  });
  await expectInvoke(agents, "notifyHooksState", [], "notify_hooks_state");
  await expectInvoke(agents, "notifyOthersSet", [false], "notify_others_set", { on: false });

  await expectInvoke(["folders"], "sessionFoldersState", [], "session_folders_state");

  const account = ["account"];
  for (const [name, command] of [
    ["accountAuthStatus", "account_auth_status"],
    ["accountSignInChoices", "account_sign_in_choices"],
    ["accountSignOut", "account_sign_out"],
  ] as const) {
    await expectInvoke(account, name, ["inherit"], command, { connection: "inherit" });
  }
  await expectInvoke(account, "accountSignIn", ["acct-fake-1", "fake-choice"], "account_sign_in", {
    connection: "acct-fake-1",
    choiceId: "fake-choice",
  });
  await expectInvoke(account, "accountSignInCancel", ["login-fake-1"], "account_sign_in_cancel", {
    loginId: "login-fake-1",
  });
  for (const choiceId of ["fake-choice", null]) {
    await expectInvoke(
      account,
      "accountSignInTerminal",
      ["inherit", choiceId],
      "account_sign_in_terminal",
      { connection: "inherit", choiceId },
    );
  }
  await expectInvoke(account, "profilesDefaultGet", [], "profiles_default_get");
  await expectInvoke(account, "profilesDefaultSet", ["acct-fake-1"], "profiles_default_set", {
    id: "acct-fake-1",
  });

  const onAccountSignIn = (await MODULES.account?.())?.onAccountSignIn as (
    cb: (e: unknown) => void,
  ) => () => void;
  expect(typeof onAccountSignIn).toBe("function");
  let handler: ((e: unknown) => void) | null = null;
  const unlisten = vi.fn();
  tauri.listen.mockReset().mockImplementation((_name: string, cb: (e: unknown) => void) => {
    handler = cb;
    return Promise.resolve(unlisten);
  });
  const heard = vi.fn();
  const stop = onAccountSignIn(heard);
  expect(tauri.listen.mock.calls[0]?.[0]).toBe("account-sign-in");
  await Promise.resolve();
  const event = { loginId: "login-fake-1", phase: "url", url: "https://example.invalid/fake" };
  (handler as ((e: unknown) => void) | null)?.({ event: "account-sign-in", id: 1, payload: event });
  expect(heard).toHaveBeenCalledWith(event);
  stop();
  await vi.waitFor(() => expect(unlisten).toHaveBeenCalledTimes(1));
});
