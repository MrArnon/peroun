import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

afterEach(() => vi.clearAllMocks());

type Wrapper = (...args: unknown[]) => Promise<unknown>;
type Module = Record<string, unknown>;

const MODULES: Record<string, () => Promise<Module>> = {
  account: () => import("../../src/profiles/accountApi") as unknown as Promise<Module>,
  ext: () => import("../../src/extensions/api") as unknown as Promise<Module>,
};

const wrapper = async (home: string, name: string): Promise<Wrapper> => {
  const module = await MODULES[home]?.();
  if (typeof module?.[name] !== "function") throw new Error(`${home} does not export ${name}`);
  return module[name] as Wrapper;
};

// The command a wrapper invokes, what it sends, and what it hands back.
async function invoked(home: string, name: string, args: unknown[], answer: unknown = null) {
  const run = await wrapper(home, name);
  tauri.invoke.mockReset().mockResolvedValue(answer);
  const result = await run(...args);
  expect(tauri.invoke, name).toHaveBeenCalledTimes(1);
  const [command, payload] = tauri.invoke.mock.calls[0] as [string, Record<string, unknown>];
  return { command, payload, result };
}

const CODE = "fake-code-0000#fake-state-0000";

test("new_wrappers_invoke_their_commands", async () => {
  let call = await invoked("account", "accountSignInCode", ["login-fake-1", CODE]);
  expect(call.command).toBe("account_sign_in_code");
  expect(call.payload).toStrictEqual({ loginId: "login-fake-1", code: CODE });

  call = await invoked("account", "accountSignInTabCode", ["pty-fake-1", CODE]);
  expect(call.command).toBe("account_sign_in_tab_code");
  expect(call.payload).toStrictEqual({ ptyId: "pty-fake-1", code: CODE });

  const state = { address: null, atPrompt: true, refused: false, ended: false, code: null };
  call = await invoked("account", "accountSignInTabState", ["pty-fake-1"], state);
  expect(call.command).toBe("account_sign_in_tab_state");
  expect(call.payload).toStrictEqual({ ptyId: "pty-fake-1" });
  expect(call.result).toStrictEqual(state);
});

test("new_wrappers_invoke_their_commands: during and agent", async () => {
  let call = await invoked("account", "accountAuthStatus", ["inherit"]);
  expect(call.command).toBe("account_auth_status");
  expect(call.payload).toEqual({ connection: "inherit" });
  expect(call.payload.during).toBeUndefined();
  for (const during of [true, false]) {
    call = await invoked("account", "accountAuthStatus", ["acct-fake-1", during]);
    expect(call.command).toBe("account_auth_status");
    expect(call.payload).toStrictEqual({ connection: "acct-fake-1", during });
  }

  const opened = { ptyId: "pty-fake-7", hint: null, via: "login" };
  call = await invoked("ext", "extMcpLogin", ["fake-server", "/fake/work", 100, 30], opened);
  expect(call.command).toBe("ext_mcp_login");
  expect(call.payload).toEqual({ name: "fake-server", folder: "/fake/work", cols: 100, rows: 30 });
  expect(call.payload.agent).toBeUndefined();
  expect(call.result).toStrictEqual(opened);
  for (const agent of [true, false]) {
    call = await invoked("ext", "extMcpLogin", ["fake-server", null, 80, 24, agent]);
    expect(call.command).toBe("ext_mcp_login");
    expect(call.payload).toStrictEqual({
      name: "fake-server",
      folder: null,
      cols: 80,
      rows: 24,
      agent,
    });
  }
});

test("new_wrappers_invoke_their_commands: the code page's opener is gone", async () => {
  const account = (await MODULES.account?.()) as Module;
  expect(account).not.toHaveProperty("accountSignInOpen");
  for (const name of ["accountSignInCode", "accountSignInTabCode", "accountSignInTabState"]) {
    expect(typeof account[name], name).toBe("function");
  }
});
