import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, afterEach, describe, expect, it } from "vitest";
import { type AgentConnection, INITIALIZE_PARAMS, openAgent } from "../src/acp/connection.js";
import { TEXT } from "../src/acp/types.js";
import { systemRootOf, windowsCommand } from "../src/acp/windows.js";

const windows = process.platform === "win32";
const ROOT = "D:\\Win";
const CMD = "D:\\Win\\System32\\cmd.exe";
const refused = { refused: TEXT.windowsUnsafe };

describe("windowsCommand", () => {
  it("shell_syntax_is_refused_on_windows", () => {
    const shim = "C:\\Tools\\alpha agent\\fake-agent.cmd";
    expect(windowsCommand(shim, ["--acp", "two words", "C:\\alpha beta\\one.json"], ROOT)).toEqual({
      file: CMD,
      args: [
        "/d",
        "/s",
        "/c",
        '""C:\\Tools\\alpha agent\\fake-agent.cmd" --acp "two words" "C:\\alpha beta\\one.json""',
      ],
      verbatim: true,
    });
    const bad = ['"', "&", "|", "<", ">", "^", "%", "!", "(", ")", "\r", "\n"];
    for (const c of bad) {
      expect(windowsCommand(`C:\\Tools\\fake${c}agent.cmd`, ["--acp"], ROOT)).toEqual(refused);
      expect(windowsCommand("C:\\Tools\\fake-agent.cmd", [`--acp${c}x`], ROOT)).toEqual(refused);
    }
    expect(windowsCommand("C:\\Tools\\fake-agent.cmd", ["--acp", "C:\\alpha\\"], ROOT)).toEqual(
      refused,
    );
    expect(windowsCommand("C:\\Tools\\fake-agent.cmd\\", ["--acp"], ROOT)).toEqual(refused);
  });

  it("windows_extensions_decide_how_a_program_starts", () => {
    for (const program of ["C:\\Tools\\fake-agent.exe", "C:\\Tools\\fake-agent.COM"]) {
      expect(windowsCommand(program, ["--acp", "two words"], ROOT)).toEqual({
        file: program,
        args: ["--acp", "two words"],
        verbatim: false,
      });
    }
    for (const program of ["C:\\Tools\\fake-agent.cmd", "C:\\Tools\\fake-agent.Bat"]) {
      expect(windowsCommand(program, ["--acp"], ROOT)).toEqual({
        file: CMD,
        args: ["/d", "/s", "/c", `""${program}" --acp"`],
        verbatim: true,
      });
    }
    for (const ext of [".ps1", ".js", ".vbs", ".wsf", ""]) {
      expect(windowsCommand(`C:\\Tools\\fake-agent${ext}`, ["--acp"], ROOT)).toEqual(refused);
    }
    for (const program of [
      "\\\\?\\C:\\Tools\\fake-agent.exe",
      "\\\\host\\share\\fake-agent.exe",
      "//host/share/fake-agent.exe",
    ]) {
      expect(windowsCommand(program, ["--acp"], ROOT)).toEqual(refused);
    }
  });

  it("system_root_falls_back", () => {
    expect(systemRootOf({ SystemRoot: "D:\\Win" })).toBe("D:\\Win");
    expect(systemRootOf({})).toBe("C:\\Windows");
    expect(systemRootOf({ SystemRoot: "Windows" })).toBe("C:\\Windows");
    expect(systemRootOf({ SystemRoot: "\\\\host\\share" })).toBe("C:\\Windows");
  });
});

const fakeAgent = join(
  dirname(fileURLToPath(import.meta.url)),
  "../../fixtures/acp/fake-agent.mjs",
);
const dirs: string[] = [];
const open: AgentConnection[] = [];
afterEach(async () => {
  await Promise.all(open.splice(0).map((c) => c.stop()));
});
afterAll(() => {
  for (const d of dirs) rmSync(d, { recursive: true, force: true });
});

function shimFolder(value: object): { root: string; shim: string; scenario: string } {
  const root = mkdtempSync(join(tmpdir(), "peroun-acp-win-"));
  dirs.push(root);
  const spaced = join(root, "alpha beta");
  mkdirSync(spaced);
  const scenario = join(spaced, "scenario.json");
  writeFileSync(
    scenario,
    JSON.stringify({
      initialize: { protocolVersion: 1, agentInfo: { name: "beta-agent", version: "9.9.9" } },
      ...value,
    }),
  );
  const shim = join(root, "fake-agent.cmd");
  writeFileSync(shim, `@"${process.execPath}" "${fakeAgent}" %*\r\n`);
  return { root, shim, scenario };
}

function start(program: string, scenario: string, cwd: string): AgentConnection {
  const conn = openAgent({ program, args: [scenario], name: "fake" }, cwd, { ...process.env });
  open.push(conn);
  return conn;
}

const answers = async (conn: AgentConnection) => {
  const result = (await conn.request("initialize", INITIALIZE_PARAMS("0.9.0"), 15_000)) as {
    agentInfo?: { name?: string };
  };
  return result.agentInfo?.name;
};

const alive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

function childrenOf(pid: number): number[] {
  const out = execFileSync(
    "powershell.exe",
    [
      "-NoProfile",
      "-Command",
      `(Get-CimInstance Win32_Process -Filter "ParentProcessId=${pid}").ProcessId`,
    ],
    { encoding: "utf8" },
  );
  return out.split(/\s+/).filter(Boolean).map(Number);
}

describe("on Windows", () => {
  it.runIf(windows)(
    "cmd_shims_run_through_cmd_exe",
    async () => {
      const { root, shim, scenario } = shimFolder({});
      const conn = start(shim, scenario, root);
      expect(await answers(conn)).toBe("beta-agent");
    },
    30_000,
  );

  it.runIf(windows)(
    "taskkill_ends_the_tree",
    async () => {
      const { root, shim, scenario } = shimFolder({ ignoreEof: true });
      const conn = start(shim, scenario, root);
      expect(await answers(conn)).toBe("beta-agent");
      const nodes = childrenOf(conn.pid as number);
      expect(nodes.length).toBeGreaterThan(0);
      await conn.stop();
      const until = Date.now() + 5_000;
      while (nodes.some(alive) && Date.now() < until) await new Promise((d) => setTimeout(d, 100));
      expect(nodes.filter(alive)).toEqual([]);
    },
    30_000,
  );

  it.runIf(windows)(
    "plain_form_shims_run",
    async () => {
      const { root, shim, scenario } = shimFolder({});
      const plain = realpathSync.native(shim);
      expect(plain.startsWith("\\\\?\\")).toBe(false);
      const conn = start(plain, scenario, root);
      expect(await answers(conn)).toBe("beta-agent");
    },
    30_000,
  );
});
