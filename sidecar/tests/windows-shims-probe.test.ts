// Facts about starting `.cmd` shims on the Windows runner; each run prints "probe:" lines.
import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, describe, expect, test } from "vitest";

const windows = process.platform === "win32";
const fake = join(dirname(fileURLToPath(import.meta.url)), "../../fixtures/acp/fake-agent.mjs");
const dirs: string[] = [];
afterAll(() => {
  for (const d of dirs) rmSync(d, { recursive: true, force: true });
});

function shimFolder(): { shim: string; scenario: string } {
  const root = mkdtempSync(join(tmpdir(), "peroun-shim-"));
  dirs.push(root);
  const folder = join(root, "alpha beta");
  mkdirSync(folder);
  const scenario = join(folder, "initialize.json");
  writeFileSync(
    scenario,
    JSON.stringify({
      initialize: { protocolVersion: 1, agentInfo: { name: "beta-agent", version: "9.9.9" } },
    }),
  );
  const shim = join(root, "fake-agent.cmd");
  writeFileSync(shim, `@"${process.execPath}" "${fake}" %*\r\n`);
  return { shim, scenario };
}

const systemRoot = () =>
  /^[A-Za-z]:\\/.test(process.env.SystemRoot ?? "") ? process.env.SystemRoot : "C:\\Windows";
const cmdExe = () => join(systemRoot() as string, "System32", "cmd.exe");
const quote = (s: string) => (s.includes(" ") ? `"${s}"` : s);

function startShim(program: string, args: string[]): ChildProcess {
  const line = `""${program}" ${args.map(quote).join(" ")}"`;
  return spawn(cmdExe(), ["/d", "/s", "/c", line], {
    windowsVerbatimArguments: true,
    windowsHide: true,
    stdio: ["pipe", "pipe", "pipe"],
  });
}

function initialize(child: ChildProcess, ms = 15000): Promise<unknown> {
  return new Promise((done) => {
    let buf = "";
    const timer = setTimeout(() => done("timeout"), ms);
    child.stdout?.on("data", (c) => {
      buf += c;
      const at = buf.indexOf("\n");
      if (at >= 0) {
        clearTimeout(timer);
        done(JSON.parse(buf.slice(0, at)));
      }
    });
    child.on("exit", (code) => {
      clearTimeout(timer);
      done(`exit ${code}`);
    });
    child.stdin?.write(
      `${JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: 1 } })}\n`,
    );
  });
}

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

describe.skipIf(!windows)("windows shims probe", () => {
  test("spawn_of_a_cmd_without_a_shell_is_refused", () => {
    const { shim, scenario } = shimFolder();
    let code: unknown = "no error";
    try {
      const c = spawn(shim, [scenario], { stdio: "ignore" });
      c.on("error", () => {});
      c.kill();
    } catch (e) {
      code = (e as NodeJS.ErrnoException).code;
    }
    console.log(`probe: spawn .cmd without shell -> ${String(code)} (node ${process.version})`);
    expect(code).toBe("EINVAL");
  });

  test("a_shim_answers_through_cmd_with_a_spaced_argument_and_taskkill_ends_its_tree", async () => {
    const { shim, scenario } = shimFolder();
    const child = startShim(shim, [scenario]);
    const answer = (await initialize(child)) as { result?: { agentInfo?: { name?: string } } };
    console.log(`probe: cmd /d /s /c shim -> ${JSON.stringify(answer).slice(0, 200)}`);
    expect(answer.result?.agentInfo?.name).toBe("beta-agent");
    const pid = child.pid as number;
    const nodes = childrenOf(pid);
    console.log(`probe: cmd ${pid} children ${nodes.join(",")}`);
    expect(nodes.length).toBeGreaterThan(0);
    execFileSync(join(systemRoot() as string, "System32", "taskkill.exe"), [
      "/PID",
      String(pid),
      "/T",
      "/F",
    ]);
    await new Promise((d) => setTimeout(d, 1000));
    const left = nodes.filter(alive);
    console.log(`probe: after taskkill /T /F, alive ${left.length} of ${nodes.length}`);
    expect(left).toEqual([]);
  });

  test("cmd_accepts_the_plain_path_and_records_the_canonical_one", async () => {
    const { shim, scenario } = shimFolder();
    const plain = realpathSync.native(shim);
    const canonical = `\\\\?\\${plain}`;
    const results: Record<string, string> = {};
    for (const [name, program] of [
      ["plain", plain],
      ["canonical", canonical],
    ]) {
      const child = startShim(program, [scenario]);
      const answer = await initialize(child, 10000);
      results[name] = typeof answer === "string" ? answer : "answered";
      try {
        execFileSync(
          join(systemRoot() as string, "System32", "taskkill.exe"),
          ["/PID", String(child.pid), "/T", "/F"],
          { stdio: "ignore" },
        );
      } catch {}
    }
    console.log(`probe: plain ${results.plain}; canonical ${results.canonical}`);
    expect(results.plain).toBe("answered");
  });
});
