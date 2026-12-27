import { readFileSync } from "node:fs";
import { isObject } from "./decode.js";

let version: string | undefined;

/** The sidecar's version, from its own manifest when one is found. */
export function clientVersion(): string {
  if (version !== undefined) return version;
  version = "0.0.0";
  for (const rel of ["../package.json", "../../package.json"]) {
    try {
      const manifest: unknown = JSON.parse(readFileSync(new URL(rel, import.meta.url), "utf8"));
      if (!isObject(manifest) || manifest.name !== "peroun-sidecar") continue;
      if (typeof manifest.version === "string") version = manifest.version;
      break;
    } catch {}
  }
  return version;
}
