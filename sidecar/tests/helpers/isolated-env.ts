// The environment a sidecar test gives the agent: every home and configuration variable under a
// temporary root, a made-up key, and none of the owner's own agent variables.
import { mkdirSync, mkdtempSync, realpathSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { isAbsolute, join, parse, relative, resolve } from "node:path";

export const AGENT_KEY_VAR = "ANTHROPIC_API_KEY";
const MADE_UP_KEY = "sk-ant-fake-isolated-test-key-0000";
const OWN_AGENT_VARS = /^(ANTHROPIC_|CLAUDE|AWS_BEARER_TOKEN_BEDROCK$)/i;

// The real path of the deepest existing ancestor, with the rest appended.
const real = (p: string): string => {
  const full = resolve(p);
  try {
    return realpathSync(full);
  } catch {
    const { dir, base } = parse(full);
    return dir === full ? full : join(real(dir), base);
  }
};

const within = (path: string, root: string) => {
  const rel = relative(root, path);
  return rel === "" || (!rel.startsWith("..") && !isAbsolute(rel));
};

const inside = (path: string, root: string) =>
  within(resolve(path), resolve(root)) || within(real(path), real(root));

const folder = (root: string, ...parts: string[]) => {
  const dir = join(root, ...parts);
  mkdirSync(dir, { recursive: true });
  return dir;
};

export function isolatedAgentEnv(
  root: string = mkdtempSync(join(tmpdir(), "peroun-agent-env-")),
  realHome: string = homedir(),
  realAgentDir: string = process.env.CLAUDE_CONFIG_DIR || join(homedir(), ".claude"),
): Record<string, string> {
  for (const owned of [realHome, realAgentDir]) {
    if (owned && inside(root, owned)) {
      throw new Error(`the isolated root ${root} lies inside the real folder ${owned}`);
    }
  }
  const home = folder(root, "home");
  const config = folder(root, "agent-config");
  const { root: drive } = parse(home);
  const env: Record<string, string> = {};
  for (const [name, value] of Object.entries(process.env)) {
    if (value !== undefined && !OWN_AGENT_VARS.test(name)) env[name] = value;
  }
  return {
    ...env,
    HOME: home,
    USERPROFILE: home,
    HOMEDRIVE: process.platform === "win32" ? drive.replace(/[\\/]$/, "") : "",
    HOMEPATH: process.platform === "win32" ? home.slice(drive.length - 1) : home,
    CLAUDE_CONFIG_DIR: config,
    CLAUDE_SECURESTORAGE_CONFIG_DIR: config,
    XDG_CONFIG_HOME: folder(root, "xdg", "config"),
    XDG_DATA_HOME: folder(root, "xdg", "data"),
    XDG_STATE_HOME: folder(root, "xdg", "state"),
    APPDATA: folder(root, "appdata", "roaming"),
    LOCALAPPDATA: folder(root, "appdata", "local"),
    CLAUDE_CODE_TMPDIR: folder(root, "agent-tmp"),
    [AGENT_KEY_VAR]: MADE_UP_KEY,
  };
}
