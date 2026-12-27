import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, expect, test } from "vitest";
import { describe, listSessions } from "../src/acp/list.js";

const FAKE = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const MARK = "PEROUN_FAKE_LIBRARY_MARK";
const dir = mkdtempSync(join(tmpdir(), "peroun-acp-env-"));
afterAll(() => {
  delete process.env[MARK];
  rmSync(dir, { recursive: true, force: true });
});

test("listings_and_checks_get_the_environment_they_are_given", async () => {
  const startEnv = { ...process.env };
  process.env[MARK] = "fake-set-after-start";
  const envOf = async (name: string, run: (agent: never) => Promise<unknown>) => {
    const log = join(dir, `${name}.log`);
    const file = join(dir, `${name}.json`);
    writeFileSync(file, JSON.stringify({ log, logEnv: true }));
    await run({ program: process.execPath, args: [FAKE, file], name: "fake-agent" } as never);
    return JSON.parse(readFileSync(log, "utf8").split("\n")[0] as string).env as Record<
      string,
      string
    >;
  };
  const listed = await envOf("list", (agent) => listSessions(agent, dir, { env: startEnv }));
  const checked = await envOf("check", (agent) => describe(agent, dir, { env: startEnv }));
  expect(listed).not.toHaveProperty(MARK);
  expect(checked).not.toHaveProperty(MARK);
});
