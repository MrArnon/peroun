import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { expect, vi } from "vitest";
import { configMocks } from "./mocks";

export type ViewProps = {
  folders: { path: string; label: string }[];
  visible: boolean;
  openEditor(path: string): void;
};

export const FOLDERS = [
  { path: "/fake/alpha", label: "alpha" },
  { path: "/fake/beta-work", label: "beta-work" },
];

const loadView = async (): Promise<ComponentType<ViewProps>> => {
  const mod = (await import("../../src/config/ConfigView")) as Record<string, unknown>;
  return (mod.ConfigView ?? mod.default) as ComponentType<ViewProps>;
};

export const renderView = async (over: Partial<ViewProps> = {}) => {
  const View = await loadView();
  const openEditor = vi.fn();
  let props: ViewProps = { folders: FOLDERS, visible: true, openEditor, ...over };
  const view = render(<View {...props} />);
  const update = (next: Partial<ViewProps>) => {
    props = { ...props, ...next };
    view.rerender(<View {...props} />);
  };
  return { ...view, update, openEditor: props.openEditor as ReturnType<typeof vi.fn> };
};

export const waitRead = async (times = 1) => {
  await waitFor(() => expect(configMocks.configOverview).toHaveBeenCalledTimes(times));
  await waitFor(() => expect(screen.queryByText("Reading…")).not.toBeInTheDocument());
};

export const openTab = async (name: "Settings" | "Hooks" | "Files") => {
  const tab = screen.getByRole("tab", { name });
  fireEvent.click(tab);
  await waitFor(() => expect(tab).toHaveAttribute("aria-selected", "true"));
  return screen.getByRole("tabpanel");
};

export const levelsList = () => screen.getByRole("list", { name: "Levels" });

export const section = (name: string) => screen.getByRole("region", { name });

export const codeTexts = (scope: Element): string[] =>
  Array.from(scope.querySelectorAll("code")).map((c) => c.textContent ?? "");

export const textOf = (el: Element) => (el.textContent ?? "").replace(/\s+/g, " ");

export const follows = (a: Node, b: Node): boolean =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

// The innermost element whose text holds `text`.
export const innermost = (scope: Element, text: string): HTMLElement => {
  const all = Array.from(scope.querySelectorAll<HTMLElement>("*")).filter((el) =>
    el.textContent?.includes(text),
  );
  const leaf = all.find(
    (el) => !Array.from(el.children).some((c) => c.textContent?.includes(text)),
  );
  if (!leaf) throw new Error(`no element holds ${text}`);
  return leaf;
};

// The smallest element around `text` that also holds every one of `needs`.
export const rowWith = (scope: Element, text: string, needs: (string | RegExp)[]): HTMLElement => {
  let el: HTMLElement | null = innermost(scope, text);
  const holds = (node: HTMLElement) =>
    needs.every((n) => (typeof n === "string" ? textOf(node).includes(n) : n.test(textOf(node))));
  while (el && !holds(el)) {
    if (el === scope) break;
    el = el.parentElement;
  }
  if (!el || !holds(el)) throw new Error(`no row around ${text}`);
  return el;
};

export const pressableWith = (scope: HTMLElement, text: string): HTMLElement => {
  const found = [
    ...within(scope).queryAllByRole("button"),
    ...within(scope).queryAllByRole("link"),
  ].find((el) => el.textContent?.includes(text));
  if (!found) throw new Error(`nothing to press holds ${text}`);
  return found;
};
