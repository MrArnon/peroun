export type LiveMcp = { name: string; status: string };

const PROBLEM = new Set(["failed", "needs-auth"]);

/** Distinct server names that failed or need sign-in in any open session. */
export function mcpProblems(bySession: ReadonlyMap<string, readonly LiveMcp[]>): number {
  const names = new Set<string>();
  for (const rows of bySession.values())
    for (const r of rows) if (PROBLEM.has(r.status)) names.add(r.name);
  return names.size;
}
