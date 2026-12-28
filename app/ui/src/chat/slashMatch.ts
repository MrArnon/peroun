export function slashMatches<C extends { name: string }>(
  commands: C[],
  query: string,
): { shown: C[]; more: number } {
  return { shown: commands.filter((c) => c.name.replace(/^\//, "").startsWith(query)), more: 0 };
}
