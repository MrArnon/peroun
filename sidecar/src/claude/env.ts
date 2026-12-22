/** Mirrors `peroun_paths::NESTED_SESSION_VARS`; a host test keeps the two lists equal. */
export const NESTED_SESSION_VARS = [
  "CLAUDECODE",
  "CLAUDE_CODE_ENTRYPOINT",
  "CLAUDE_CODE_SSE_PORT",
  "CLAUDE_CODE_EXECPATH",
  "CLAUDE_CODE_SESSION_ID",
  "CLAUDE_CODE_CHILD_SESSION",
  "CLAUDE_CODE_CHILD_NOTES_DIR",
  "CLAUDE_CODE_SESSION_ATTENDED",
  "CLAUDE_CODE_MESSAGING_SOCKET",
  "CLAUDE_CODE_MESSAGING_TOKEN",
  "CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS",
  "CLAUDE_PID",
  "CLAUDE_EFFORT",
  "AI_AGENT",
];

const MARKERS = new Set(NESTED_SESSION_VARS);

const envName = (k: string) => (process.platform === "win32" ? k.toUpperCase() : k);

/** Names the profile settings blank; the host's isolation policy decides them. */
export function blankedNames(settings: object | undefined): Set<string> {
  const env = (settings as { env?: unknown } | undefined)?.env;
  const out = new Set<string>();
  if (env && typeof env === "object" && !Array.isArray(env)) {
    for (const [k, v] of Object.entries(env)) if (v === "") out.add(envName(k));
  }
  return out;
}

const PROFILE_STRIP_PREFIXES = ["ANTHROPIC_", "CLAUDE_CODE_"];
const PROFILE_KEEP = new Set(["CLAUDE_CONFIG_DIR"]);

/** A profile brings its own agent settings, so none of the user's are inherited. */
function profileStrips(k: string): boolean {
  const upper = k.toUpperCase();
  if (PROFILE_KEEP.has(upper)) return false;
  return PROFILE_STRIP_PREFIXES.some((p) => upper.startsWith(p));
}

export type ChildEnvOptions = {
  extra?: Record<string, string>;
  profile: boolean;
  blanked: Set<string>;
};

/**
 * The agent's environment. Every session drops the nested-session markers. A profile also drops
 * the user's agent variables and every blanked name; "Use my settings" keeps the rest, as
 * `claude` in the user's terminal would.
 */
export function childEnv(
  { extra, profile, blanked }: ChildEnvOptions,
  source: NodeJS.ProcessEnv = process.env,
): Record<string, string | undefined> {
  const env: Record<string, string | undefined> = {};
  for (const [k, v] of Object.entries(source)) {
    if (MARKERS.has(k.toUpperCase())) continue;
    if (profile && (profileStrips(k) || blanked.has(envName(k)))) continue;
    env[k] = v;
  }
  return { ...env, ...extra };
}
