import { writeFileSync } from "node:fs";
import "./fake-sidecar.mjs";

// A sidecar whose own stop takes longer than the old single wait.
const delay = Number(process.env.FAKE_STOP_DELAY_MS ?? "2500");

process.stdin.on("end", () => {
  setTimeout(() => {
    if (process.env.FAKE_STOPPED_FILE) writeFileSync(process.env.FAKE_STOPPED_FILE, "clean");
    process.exit(0);
  }, delay);
});
