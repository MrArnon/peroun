// Answers as fake-sidecar.mjs does. On its first request it starts a Node child that starts a
// detached sleeper and exits at once, so the sleeper's parent is gone. The sleeper writes its pid
// to FAKE_PID_FILE. With FAKE_EXIT_AFTER_SPAWN=1 this sidecar exits once that file exists.
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import "./fake-sidecar.mjs";

const sleeper = `
const { renameSync, writeFileSync } = require("node:fs");
const file = process.env.FAKE_PID_FILE;
writeFileSync(file + ".tmp", String(process.pid));
renameSync(file + ".tmp", file);
setTimeout(() => {}, 600000);
`;

const intermediate = `
const { spawn } = require("node:child_process");
const child = spawn(process.execPath, ["-e", ${JSON.stringify(sleeper)}], {
  detached: true,
  windowsHide: true,
  stdio: "ignore",
});
child.unref();
process.exit(0);
`;

function startTree() {
  spawn(process.execPath, ["-e", intermediate], { windowsHide: true, stdio: "ignore" });
  if (process.env.FAKE_EXIT_AFTER_SPAWN !== "1") return;
  const file = process.env.FAKE_PID_FILE;
  const poll = setInterval(() => {
    if (!existsSync(file)) return;
    clearInterval(poll);
    process.exit(0);
  }, 50);
}

process.stdin.once("data", startTree);
