import type { ConfigOverview, FormKind, SettingRow } from "../types";

export type SectionId = FormKind | "other";

export const SECTIONS: { id: SectionId; title: string }[] = [
  { id: "permissions", title: "Permissions" },
  { id: "environment", title: "Environment" },
  { id: "model", title: "Model" },
  { id: "statusLine", title: "Status line" },
  { id: "outputStyle", title: "Output style" },
  { id: "other", title: "Other keys" },
];

export const ENV_MODEL = "env.ANTHROPIC_MODEL";
export const DEFAULT_MODE = "permissions.defaultMode";

const under = (path: string, key: string) => path === key || path.startsWith(`${key}.`);

/** The section a key path shows in; hooks show in their own tab. */
export function sectionOf(path: string): SectionId | null {
  if (under(path, "hooks") || path === "disableAllHooks") return null;
  if (path === "model" || path === ENV_MODEL) return "model";
  if (under(path, "permissions")) return "permissions";
  if (under(path, "env")) return "environment";
  if (under(path, "statusLine")) return "statusLine";
  if (under(path, "outputStyle")) return "outputStyle";
  return "other";
}

export type PathRows =
  | { path: string; list: false; winner: SettingRow | null; others: SettingRow[] }
  | { path: string; list: true; rows: SettingRow[] };

const isList = (r: SettingRow) => r.value.kind === "plain" && Array.isArray(r.value.value);

export function rowsOf(overview: ConfigOverview, section: SectionId): PathRows[] {
  const rank = new Map(overview.levels.map((l, i) => [l.level, i]));
  const all = overview.settings
    .flatMap((s) => s.rows)
    .sort((a, b) => (rank.get(a.level) ?? 99) - (rank.get(b.level) ?? 99));
  const paths = [...new Set([...overview.effective, ...all].map((r) => r.path))].filter(
    (p) => sectionOf(p) === section,
  );
  if (section === "model") paths.sort((a, b) => Number(b === ENV_MODEL) - Number(a === ENV_MODEL));
  return paths.map((path): PathRows => {
    const rows = all.filter((r) => r.path === path);
    if (rows.some(isList)) return { path, list: true, rows };
    const winner =
      overview.effective.find((r) => r.path === path) ?? rows.find((r) => !r.overridden) ?? null;
    const others = rows.filter((r) => r !== winner && r.level !== winner?.level);
    return { path, list: false, winner, others };
  });
}

/** Every row of a section's paths, winners and lists alike. */
export const rowsIn = (paths: PathRows[]): SettingRow[] =>
  paths.flatMap((p) => (p.list ? p.rows : [...(p.winner ? [p.winner] : []), ...p.others]));
