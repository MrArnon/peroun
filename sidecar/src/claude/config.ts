import { posix, win32 } from "node:path";
import { filterEscalatingDefaultMode, resolveSettings } from "@anthropic-ai/claude-agent-sdk";
import { MAX_PATH_CHARS } from "../acp/types.js";
import { type ConfigProvenance, type ConfigTier, isPermissionMode } from "../protocol.js";
import { modelOverride, within } from "./settings.js";

export const PROVENANCE_TIMEOUT_MS = 10_000;
export const MAX_TIER_KEYS = 5_000;
export const MAX_KEY_PATH_CHARS = 512;
export const MAX_TIERS = 8;

/** The library's settings merge, as `resolveConfig` calls it. */
export type Resolve = (opts: {
  cwd: string;
  settingSources: string[];
  readRegistryPolicy?: () => unknown;
}) => Promise<unknown>;

// Mirrors the core's limit of the same name.
const MAX_STYLE_NAME_CHARS = 100;
const MAX_SOURCE_CHARS = 32;
const READ_ERROR = "The agent's settings could not be read";

type Dict = Record<string, unknown>;

const isDict = (v: unknown): v is Dict => typeof v === "object" && v !== null && !Array.isArray(v);
const chars = (v: string) => [...v].length;
// A lone surrogate is here too: the host's JSON parser refuses one.
// biome-ignore lint/suspicious/noControlCharactersInRegex: control characters are what it finds
const CONTROL = /[\u0000-\u001f\u007f-\u009f]|\p{Cs}/u;

const FAILED: ConfigProvenance = {
  tiers: [],
  effective: {
    model: null,
    envModel: null,
    defaultMode: null,
    outputStyle: null,
    disableAllHooks: false,
    managedHooksOnly: false,
    managedRulesOnly: false,
  },
  error: READ_ERROR,
};

const pathOf = (v: unknown, platform: string): string | null =>
  typeof v === "string" &&
  chars(v) <= MAX_PATH_CHARS &&
  (platform === "win32" ? win32 : posix).isAbsolute(v) &&
  !CONTROL.test(v)
    ? v
    : null;

const showable = (segment: string) => segment.length > 0 && !CONTROL.test(segment);

/** The dotted paths a tier's settings set, without any value. */
function keysOf(settings: unknown): string[] {
  const keys: string[] = [];
  const walk = (value: unknown, path: string, depth: number) => {
    if (keys.length >= MAX_TIER_KEYS || chars(path) > MAX_KEY_PATH_CHARS) return;
    const hookEvent = depth === 2 && path.startsWith("hooks.");
    if (!isDict(value) || hookEvent || Object.keys(value).length === 0) {
      if (depth > 0) keys.push(path);
      return;
    }
    for (const [k, v] of Object.entries(value)) {
      if (showable(k)) walk(v, depth === 0 ? k : `${path}.${k}`, depth + 1);
    }
  };
  walk(settings, "", 0);
  return keys;
}

function tierOf(raw: unknown, platform: string): ConfigTier | null {
  if (!isDict(raw) || typeof raw.source !== "string") return null;
  const source = [...raw.source]
    .filter((c) => !CONTROL.test(c))
    .slice(0, MAX_SOURCE_CHARS)
    .join("");
  if (source.length === 0) return null;
  return { source, path: pathOf(raw.path, platform), keys: keysOf(raw.settings) };
}

function modeOf(resolved: unknown): string | null {
  try {
    const filtered = filterEscalatingDefaultMode(resolved as never) as unknown;
    const permissions = isDict(filtered) ? filtered.permissions : undefined;
    const mode = isDict(permissions) ? permissions.defaultMode : undefined;
    return isPermissionMode(mode) || mode === "bypassPermissions" ? mode : null;
  } catch {
    return null;
  }
}

const styleOf = (v: unknown): string | null =>
  typeof v === "string" && chars(v) >= 1 && chars(v) <= MAX_STYLE_NAME_CHARS && !CONTROL.test(v)
    ? v
    : null;

function provenanceOf(resolved: unknown, platform: string): ConfigProvenance {
  if (!isDict(resolved)) return FAILED;
  const effective = isDict(resolved.effective) ? resolved.effective : {};
  const env = isDict(effective.env) ? effective.env : {};
  const sources = Array.isArray(resolved.sources) ? resolved.sources : [];
  const tiers = sources
    .map((raw) => tierOf(raw, platform))
    .filter((t): t is ConfigTier => t !== null)
    .slice(0, MAX_TIERS);
  return {
    tiers,
    effective: {
      model: modelOverride(effective.model) ?? null,
      envModel: modelOverride(env.ANTHROPIC_MODEL) ?? null,
      defaultMode: modeOf(resolved),
      outputStyle: styleOf(effective.outputStyle),
      disableAllHooks: effective.disableAllHooks === true,
      managedHooksOnly: effective.allowManagedHooksOnly === true,
      managedRulesOnly: effective.allowManagedPermissionRulesOnly === true,
    },
    error: null,
  };
}

/** Which source the agent's own merge takes each setting from, for a session in `cwd`. */
export function resolveConfig(
  cwd: string,
  deps: { resolve?: Resolve; platform?: string; timeoutMs?: number } = {},
): Promise<ConfigProvenance> {
  const resolve = deps.resolve ?? (resolveSettings as unknown as Resolve);
  const platform = deps.platform ?? process.platform;
  const sources = ["user", "project", "local"];
  return within(
    async () => provenanceOf(await resolve({ cwd, settingSources: sources }), platform),
    deps.timeoutMs ?? PROVENANCE_TIMEOUT_MS,
    FAILED,
  );
}
