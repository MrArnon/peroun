import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import type { ConfigItem, ConfigOverview, PluginItems, Preview } from "../../src/config/types";
import { overview } from "../config-view/fixtures";
import { configMocks } from "../config-view/mocks";

export const PLUGIN = "demo-tools@demo-market";
export const PLUGIN_LINE = `Part of plugin ${PLUGIN}; change it through the plugin`;

export const noPluginItems = (): PluginItems => ({ items: [], hooks: [], status: null });

export const preview = (label: string, previewId: string): Preview => ({
  previewId,
  label,
  path: `/home/fake/.agent/${label}`,
  diff: { hunks: [], binary: false, tooLarge: false } as unknown as Preview["diff"],
  problems: [],
  warnings: [],
  commands: [],
  reach: { sessions: 0, restart: 0, categories: [] },
});

export const setUpRows = () => {
  configMocks.configPluginItems = vi.fn().mockResolvedValue(noPluginItems());
  configMocks.configDeleted = vi.fn().mockResolvedValue([]);
};

export const withLevelItems = (items: ConfigItem[], base = overview()): ConfigOverview => ({
  ...base,
  levels: base.levels.map((l) => ({
    ...l,
    items: [...l.items, ...items.filter((i) => i.level === l.level)],
  })),
});

export const heading = (scope: HTMLElement, name: string) =>
  within(scope).getByRole("heading", { name: new RegExp(`^${name}\\b`) });

// The nearest ancestor of a group heading that holds exactly one button matching `button`.
export const groupOf = (h: HTMLElement, button: RegExp): HTMLElement => {
  let node: HTMLElement | null = h.parentElement;
  while (node) {
    if (within(node).queryAllByRole("button", { name: button }).length === 1) return node;
    node = node.parentElement;
  }
  throw new Error(`no group around ${h.textContent} with one ${button} button`);
};

export const isDisabled = (el: HTMLElement) =>
  (el as HTMLButtonElement).disabled === true || el.getAttribute("aria-disabled") === "true";

export const escaped = (s: string) => new RegExp(s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));

const levelField = () => screen.queryByRole("combobox", { name: /level/i });

// "New…" may ask the core at once or open a form first; either way it may only aim at User.
export const expectNewAtUserOnly = async (kind: string) => {
  await waitFor(() => {
    const asked = configMocks.configNew?.mock.calls.length ?? 0;
    const review = screen.queryByRole("button", { name: /^Review$/ });
    if (asked === 0 && !levelField() && review && !isDisabled(review)) fireEvent.click(review);
    expect(asked > 0 || levelField() !== null).toBe(true);
  });
  const field = levelField();
  if (field && (configMocks.configNew?.mock.calls.length ?? 0) === 0) {
    const options = within(field).getAllByRole("option");
    expect(options.length).toBeGreaterThan(0);
    for (const o of options) expect(o.textContent ?? "").toMatch(/User/);
    return;
  }
  const [level, , itemKind] = configMocks.configNew.mock.calls[0] as unknown[];
  expect(level).toBe("user");
  expect(itemKind).toBe(kind);
};
