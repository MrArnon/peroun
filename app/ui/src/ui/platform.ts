export type OsName = "mac" | "windows" | "linux";

/** The system the window runs on, from the user agent. */
export function osName(): OsName {
  const agent = navigator.userAgent;
  if (/Mac|iPhone|iPad/.test(agent)) return "mac";
  if (/Win/.test(agent)) return "windows";
  return "linux";
}
