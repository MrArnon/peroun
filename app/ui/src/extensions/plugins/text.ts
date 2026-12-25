import type {
  Component,
  ComponentKind,
  JobError,
  Plugin,
  PluginAction,
  PluginScope,
  Scope,
} from "../api";

export const plural = (n: number, one: string, many: string) =>
  `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

export const SCOPE_BADGE: Record<PluginScope, string> = {
  user: "You",
  project: "Project",
  local: "Local",
  managed: "Managed",
  other: "Other",
};

export const SCOPE_PHRASE: Record<PluginScope, string> = {
  user: "installed for you, everywhere",
  project: "installed for everyone in this folder",
  local: "installed for you, in this folder",
  managed: "set by your organisation",
  other: "installed",
};

const PROGRESS: Record<PluginAction, string> = {
  install: "Installing",
  uninstall: "Uninstalling",
  enable: "Turning on",
  disable: "Turning off",
  update: "Updating",
};

export const progress = (action: PluginAction, name?: string) =>
  name ? `${PROGRESS[action]} ${name}…` : `${PROGRESS[action]}…`;

export const INSTALL_SCOPES: { scope: Scope; label: string }[] = [
  { scope: "user", label: "For you, everywhere" },
  { scope: "project", label: "For everyone in this folder" },
  { scope: "local", label: "For you, in this folder" },
];

const KINDS: { kind: ComponentKind; one: string; many: string }[] = [
  { kind: "skill", one: "skill", many: "skills" },
  { kind: "agent", one: "agent", many: "agents" },
  { kind: "command", one: "command", many: "commands" },
  { kind: "hook", one: "hook", many: "hooks" },
  { kind: "mcpServer", one: "MCP server", many: "MCP servers" },
  { kind: "lspServer", one: "language server", many: "language servers" },
  { kind: "other", one: "other part", many: "other parts" },
];

export const kindLabel = (kind: ComponentKind) =>
  (KINDS.find((k) => k.kind === kind) ?? KINDS[KINDS.length - 1]).one;

export const componentCounts = (components: Component[]) =>
  KINDS.map(({ kind, one, many }) => {
    const n = components.filter((c) => c.kind === kind).length;
    return n > 0 ? plural(n, one, many) : null;
  })
    .filter((s) => s !== null)
    .join(" · ");

export const actionScope = (scope: PluginScope): Scope | undefined =>
  scope === "user" || scope === "project" || scope === "local" ? scope : undefined;

export const matches = (query: string, ...fields: (string | null)[]) => {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return fields.some((f) => f?.toLowerCase().includes(q));
};

export const tokenCount = (n: number) => `about ${plural(n, "token", "tokens")}`;

export const lastSegment = (path: string) =>
  path
    .split(/[\\/]+/)
    .filter(Boolean)
    .at(-1) ?? path;

export const errorMessage = (error: JobError | unknown) => {
  if (typeof error === "string" && error) return error;
  if (typeof error === "object" && error !== null && "message" in error) {
    const m = (error as { message: unknown }).message;
    if (typeof m === "string" && m) return m;
  }
  return "Something went wrong";
};

export const isManaged = (p: Plugin) => p.scope === "managed";

export const keyed = <T>(items: T[], key: (item: T) => string) => {
  const seen = new Map<string, number>();
  return items.map((item) => {
    const base = key(item);
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    return { item, key: n === 0 ? base : `${base}\u0000${n}` };
  });
};
