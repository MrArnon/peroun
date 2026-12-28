import type { OtherLevel } from "../types";

export const TEXT_OTHERS_READ_ONLY =
  "Read-only. Peroun shows these files; each agent reads them itself.";

export const OTHER_LEVEL_WORDS: Record<OtherLevel, string> = {
  system: "System",
  user: "User",
  project: "Project",
};
