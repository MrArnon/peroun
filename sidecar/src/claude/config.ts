import { NOT_AVAILABLE } from "../acp/types.js";
import type { ConfigProvenance } from "../protocol.js";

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

/** Which source the agent's own merge takes each setting from, for a session in `cwd`. */
export async function resolveConfig(
  _cwd: string,
  _deps?: { resolve?: Resolve; platform?: string; timeoutMs?: number },
): Promise<ConfigProvenance> {
  throw new Error(NOT_AVAILABLE);
}
