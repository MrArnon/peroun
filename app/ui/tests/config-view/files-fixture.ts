import type { ConfigItem, ConfigOverview } from "../../src/config/types";
import { item, overview } from "./fixtures";

export const FILE_ITEMS: ConfigItem[] = [
  item("cfg-10", "project", "instructions", "fake-instructions.md"),
  item("cfg-11", "project", "memory", "MEMORY.md"),
  item("cfg-12", "project", "agent", "fake-reviewer", { description: "Fake project reviewer" }),
  item("cfg-13", "user", "agent", "fake-reviewer", {
    description: "Fake user reviewer",
    shadowedBy: "project",
  }),
  item("cfg-14", "user", "agent", "fake-broken", {
    problem: "Fake front matter problem at line 2",
  }),
  item("cfg-15", "user", "command", "fake-ns:fake-cmd"),
  item("cfg-16", "user", "skill", "fake-skill", { path: "/home/fake/.agent/skills/fake-skill" }),
  item("cfg-17", "project", "outputStyle", "fake-style", { readOnly: "Fake read-only reason" }),
];

export const withItems = (items: ConfigItem[]): ConfigOverview => {
  const base = overview();
  return {
    ...base,
    levels: base.levels.map((l) => ({
      ...l,
      items: [...l.items, ...items.filter((i) => i.level === l.level)],
    })),
  };
};

export const GROUPS: [string, number][] = [
  ["Instructions", 1],
  ["Memory", 1],
  ["Agents", 3],
  ["Commands", 1],
  ["Skills", 1],
  ["Output styles", 1],
];
