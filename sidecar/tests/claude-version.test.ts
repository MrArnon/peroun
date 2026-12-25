import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, expect, test } from "vitest";
import { claudeVersion } from "../src/claude/backend.js";

const dirs: string[] = [];
afterEach(() => {
  for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
});

function script(body: string): string {
  const dir = mkdtempSync(join(tmpdir(), "peroun-version-"));
  dirs.push(dir);
  const path = join(dir, "claude");
  writeFileSync(path, `#!/bin/sh\n${body}\n`);
  chmodSync(path, 0o755);
  return path;
}

const unix = process.platform !== "win32";

test.runIf(unix)("version_is_read_from_stdout", async () => {
  expect(await claudeVersion(script('echo "2.1.355 (Claude Code)"'))).toBe("2.1.355 (Claude Code)");
});

function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

const recordedPid = (path: string) => {
  try {
    const pid = Number(readFileSync(join(dirname(path), "pid"), "utf8"));
    return pid > 0 ? pid : null;
  } catch {
    return null;
  }
};

test.runIf(unix)(
  "version_ignoring_sigterm_is_killed_and_reads_as_unknown",
  async () => {
    // Under load the script may not record its pid in time; the file is renamed into place.
    for (const limit of [800, 3_000, 10_000]) {
      const path = script(
        'trap \'\' TERM\nd="$(dirname "$0")"\necho $$ > "$d/pid.tmp" && mv "$d/pid.tmp" "$d/pid"\nexec sleep 20',
      );
      const started = Date.now();
      expect(await claudeVersion(path, limit)).toBeNull();
      expect(Date.now() - started).toBeLessThan(limit + 2_200);
      const pid = recordedPid(path);
      if (pid === null) continue;
      const reaped = Date.now() + 2_000;
      while (alive(pid) && Date.now() < reaped) await new Promise((r) => setTimeout(r, 50));
      expect(alive(pid)).toBe(false);
      return;
    }
    throw new Error("the script never recorded its pid");
  },
  30_000,
);

test.runIf(unix)("version_whose_grandchild_holds_stdout_never_hangs", async () => {
  const started = Date.now();
  expect(await claudeVersion(script("trap '' TERM\nsleep 3 &\nexec sleep 20"), 300)).toBeNull();
  expect(Date.now() - started).toBeLessThan(3_000);
});

test("missing_binary_reads_as_unknown", async () => {
  expect(await claudeVersion(join(tmpdir(), "peroun-no-such-claude"), 300)).toBeNull();
});
