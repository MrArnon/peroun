// A line program for terminal tests: prints "ready", answers each line in upper case, and
// "quit <code>" exits with that code. "early <code>" prints, then exits at once.
import { createInterface } from "node:readline";

const [mode, code] = process.argv.slice(2);
if (mode === "early") {
  process.stdout.write("early-output\r\n", () => process.exit(Number(code)));
} else {
  process.stdout.write("ready\r\n");
  createInterface({ input: process.stdin }).on("line", (raw) => {
    const line = raw.trim();
    const quit = /^quit (\d+)$/.exec(line);
    if (quit) {
      process.stdout.write("bye\r\n", () => process.exit(Number(quit[1])));
      return;
    }
    process.stdout.write(`${line.toUpperCase()}\r\n`);
  });
}
