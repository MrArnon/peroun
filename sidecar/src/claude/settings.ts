import { filterEscalatingDefaultMode, resolveSettings } from "@anthropic-ai/claude-agent-sdk";
import { EFFORT_LEVELS, isEffortLevel, isPermissionMode } from "../protocol.js";

export type SettingsSnapshot = {
  model: string | null;
  effort: string | null;
  mode: string | null;
  /**
   * The settings files' `ANTHROPIC_MODEL`, which outranks their `model`: a model id, or null when
   * it is set to something that is not one. Absent when they do not set it.
   */
  envModel?: string | null;
};

export const UNKNOWN_SETTINGS: SettingsSnapshot = { model: null, effort: null, mode: null };

export const SETTINGS_READ_TIMEOUT_MS = 3000;

export type ReadSettings = (cwd: string) => Promise<SettingsSnapshot>;

export type ResolveFn = (opts: {
  cwd: string;
  settingSources: string[];
  readRegistryPolicy?: () => { hklm: null; hkcu: null };
}) => Promise<unknown>;

export type FilterFn = (resolved: unknown) => unknown;

type Dict = Record<string, unknown>;

const isDict = (v: unknown): v is Dict => typeof v === "object" && v !== null;

const MODEL_ID = /^[A-Za-z0-9._:/@[\]-]{1,200}$/;

/**
 * An `ANTHROPIC_MODEL` value as Peroun may pass it on: the id itself, null for anything that does
 * not look like a model id (it may be a secret pasted in the wrong place), undefined when unset.
 */
export function modelOverride(value: unknown): string | null | undefined {
  if (value === undefined || value === "") return undefined;
  return typeof value === "string" && MODEL_ID.test(value) && !value.includes("://") ? value : null;
}

/** Settles with `fallback` when `p` rejects or takes longer than `ms`; never rejects. */
export function within<T>(p: () => Promise<T>, ms: number, fallback: T): Promise<T> {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve(fallback), ms);
    // A read that never answers must not keep the sidecar alive at exit.
    timer.unref?.();
    const done = (v: T) => {
      clearTimeout(timer);
      resolve(v);
    };
    try {
      p().then(done, () => done(fallback));
    } catch {
      done(fallback);
    }
  });
}

function snapshotOf(resolved: unknown, filter: FilterFn): SettingsSnapshot {
  const effective = isDict(resolved) && isDict(resolved.effective) ? resolved.effective : {};
  const filtered = filter(resolved);
  const permissions =
    isDict(filtered) && isDict(filtered.permissions) ? filtered.permissions : undefined;
  const mode = permissions?.defaultMode;
  const env = isDict(effective.env) ? effective.env : {};
  const envModel = modelOverride(env.ANTHROPIC_MODEL);
  return {
    ...(envModel === undefined ? {} : { envModel }),
    model: typeof effective.model === "string" && effective.model ? effective.model : null,
    effort: isEffortLevel(effective.effortLevel) ? effective.effortLevel : null,
    // bypassPermissions is reported so the pill can show it; it is never sent back.
    mode: isPermissionMode(mode) || mode === "bypassPermissions" ? mode : "default",
  };
}

/** The settings the agent would start with, read locally by the SDK's own merge engine. */
export function readAgentSettings(
  cwd: string,
  deps: { resolve?: ResolveFn; filter?: FilterFn; platform?: string; timeoutMs?: number } = {},
): Promise<SettingsSnapshot> {
  const resolve = deps.resolve ?? (resolveSettings as unknown as ResolveFn);
  const filter = deps.filter ?? (filterEscalatingDefaultMode as unknown as FilterFn);
  const platform = deps.platform ?? process.platform;
  return within(
    async () => {
      const resolved = await resolve({
        cwd,
        settingSources: ["user", "project", "local"],
        // reg.exe can hold the sidecar for seconds; the agent's own report corrects the mode later.
        ...(platform === "win32" ? { readRegistryPolicy: () => ({ hklm: null, hkcu: null }) } : {}),
      });
      return snapshotOf(resolved, filter);
    },
    deps.timeoutMs ?? SETTINGS_READ_TIMEOUT_MS,
    UNKNOWN_SETTINGS,
  );
}

const rank = (level: string) => (EFFORT_LEVELS as readonly string[]).indexOf(level);

export function clampEffort(level: string | null, levels: string[]): string | null {
  if (level === null) return null;
  if (levels.length === 0 || levels.includes(level)) return level;
  const ranked = [...levels].sort((a, b) => rank(a) - rank(b));
  const below = ranked.filter((l) => rank(l) <= rank(level));
  return below.at(-1) ?? ranked[0] ?? null;
}
