// A sign-in program for the sign-in tests: with "--out <file>" among its arguments it writes its
// folder, arguments and two variables there as JSON, then exits 0.
import { renameSync, writeFileSync } from "node:fs";

const args = process.argv.slice(2);
const at = args.indexOf("--out");
if (at >= 0 && args[at + 1]) {
  const out = args[at + 1];
  const seen = {
    cwd: process.cwd(),
    args,
    env: {
      FAKE_AGENT_ONLY: process.env.FAKE_AGENT_ONLY ?? null,
      SAMPLE_LOGIN_MODE: process.env.SAMPLE_LOGIN_MODE ?? null,
    },
  };
  writeFileSync(`${out}.part`, JSON.stringify(seen));
  renameSync(`${out}.part`, out);
}
