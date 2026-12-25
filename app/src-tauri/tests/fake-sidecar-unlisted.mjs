// The fake sidecar, but a dry rewind lists none of its files: each is hidden or too long.
import fs from "node:fs";
import { syncBuiltinESMExports } from "node:module";

const write = fs.writeSync;
fs.writeSync = (fd, text, ...rest) => {
  const msg = fd === 1 && typeof text === "string" ? JSON.parse(text) : null;
  if (Array.isArray(msg?.result?.filesChanged) && msg.result.insertions > 0) {
    msg.result = { ...msg.result, filesChanged: [], filesTotal: 1 };
    return write(fd, `${JSON.stringify(msg)}\n`, ...rest);
  }
  return write(fd, text, ...rest);
};
syncBuiltinESMExports();
await import("./fake-sidecar.mjs");
