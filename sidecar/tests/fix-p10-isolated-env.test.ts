import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { isolatedAgentEnv, refuseReal } from "./helpers/isolated-env.js";

const base = mkdtempSync(join(tmpdir(), "peroun-home-tmp-"));
afterAll(() => rmSync(base, { recursive: true, force: true }));

describe("the isolated root and a temporary folder inside the home", () => {
  const home = join(base, "fake-home");
  const temp = join(home, "AppData", "Local", "Temp");
  const agent = join(home, ".fake-agent");
  mkdirSync(temp, { recursive: true });
  mkdirSync(agent, { recursive: true });

  it("allows a root in the temporary folder", () => {
    expect(() => refuseReal(join(temp, "isolated"), home, agent, temp)).not.toThrow();
  });

  it("still refuses the rest of the home and the agent folder", () => {
    expect(() => refuseReal(join(home, "elsewhere"), home, agent, temp)).toThrow();
    expect(() => refuseReal(join(agent, "isolated"), home, agent, temp)).toThrow();
    const agentInTemp = join(temp, "fake-agent");
    expect(() => refuseReal(join(agentInTemp, "x"), home, agentInTemp, temp)).toThrow();
  });

  it("refuses a home that is the temporary folder or lies inside it", () => {
    expect(() => refuseReal(join(home, "x"), home, agent, home)).toThrow();
    expect(() => refuseReal(join(home, "nested"), home, agent, base)).toThrow();
  });

  it("gives a root under the real temporary folder when the home lies above it", () => {
    const realTemp = tmpdir();
    const env = isolatedAgentEnv(join(base, "under-home"), dirname(realTemp), join(base, "none"));
    expect(env.HOME.startsWith(join(base, "under-home"))).toBe(true);
    expect(() =>
      refuseReal(join(dirname(realTemp), "peroun-fake-beside"), dirname(realTemp), "", realTemp),
    ).toThrow();
  });
});
