import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentProps } from "react";
import { expect, vi } from "vitest";
import { McpPanel } from "../../../src/extensions/mcp/McpPanel";
import type { Jobs } from "../../../src/extensions/parts/jobs";
import { StatusShape } from "../../../src/extensions/parts/StatusShape";
import { listeners } from "../../workspace/helpers";
import { extListeners, makeJobs } from "./mocks";

type McpProps = ComponentProps<typeof McpPanel>;
export type ShapeKind = ComponentProps<typeof StatusShape>["kind"];

export const SHAPE_KINDS: ShapeKind[] = [
  "ok",
  "off",
  "problem",
  "attention",
  "busy",
  "managed",
  "unknown",
];

export const renderPanel = (over: Partial<McpProps> = {}) => {
  const { run, toast } = makeJobs();
  const onOpenTerminal = vi.fn();
  const onLiveStatus = vi.fn();
  let props: McpProps = {
    folder: null,
    jobs: { run, toast } as unknown as Jobs,
    visible: true,
    onOpenTerminal,
    onLiveStatus,
    ...over,
  };
  const view = render(<McpPanel {...props} />);
  const update = (next: Partial<McpProps>) => {
    props = { ...props, ...next };
    view.rerender(<McpPanel {...props} />);
  };
  return { ...view, update, run, toast, onOpenTerminal, onLiveStatus };
};

export const serverList = () => screen.getByRole("list", { name: "MCP servers" });

export const findRow = (name: string): HTMLElement | undefined =>
  within(serverList())
    .queryAllByRole("listitem")
    .find((li) => li.textContent?.includes(name));

export const rowOf = (name: string): HTMLElement => {
  const row = findRow(name);
  if (!row) throw new Error(`no row for ${name}`);
  return row;
};

export const waitForRow = async (name: string) => {
  await waitFor(() => expect(findRow(name)).toBeDefined());
  return rowOf(name);
};

export const checkNow = async (firstServer: string) => {
  fireEvent.click(screen.getByRole("button", { name: "Check now" }));
  return waitForRow(firstServer);
};

export const nameButton = (row: HTMLElement, name: string) => {
  const button = within(row)
    .getAllByRole("button")
    .find((b) => b.textContent?.includes(name));
  if (!button) throw new Error(`no name button for ${name}`);
  return button;
};

export const openDetails = async (name: string) => {
  fireEvent.click(nameButton(rowOf(name), name));
  return screen.findByRole("heading", { name });
};

const menuButton = (name: string) =>
  within(rowOf(name)).getByRole("button", { name: `More actions for ${name}` });

export const openMenu = async (name: string) => {
  fireEvent.click(menuButton(name));
  return screen.findByRole("menu");
};

export const closeMenu = async (name: string) => {
  fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
  if (screen.queryByRole("menu")) fireEvent.click(menuButton(name));
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
};

export const agentEvent = (sessionKey: string, event: { kind: string; [k: string]: unknown }) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event });
  });

export const extChanged = (what: string) =>
  act(() => {
    extListeners.changed?.({ what });
  });

const stripTitle = (svg: string) => svg.replace(/<title>[\s\S]*?<\/title>/g, "");

export const shapeOf = (kind: ShapeKind, text = "x") => {
  const host = document.createElement("div");
  const view = render(<StatusShape kind={kind} text={text} />, { container: host });
  const svg = host.querySelector("svg");
  const html = stripTitle(svg?.innerHTML ?? "");
  view.unmount();
  return html;
};

export const shapesIn = (el: HTMLElement) =>
  Array.from(el.querySelectorAll("svg")).map((svg) => stripTitle(svg.innerHTML));

export const expectShape = (row: HTMLElement, kind: ShapeKind, text: string) => {
  const mine = shapeOf(kind, text);
  const inRow = shapesIn(row);
  expect(inRow).toContain(mine);
  for (const other of SHAPE_KINDS) {
    const theirs = shapeOf(other, text);
    if (theirs !== mine) expect(inRow).not.toContain(theirs);
  }
};

export const hasWord = (el: HTMLElement, word: string) => {
  const re = new RegExp(`(^|[^\\w-])${word}([^\\w-]|$)`);
  return [el, ...Array.from(el.querySelectorAll<HTMLElement>("*"))].some((node) =>
    re.test(node.textContent ?? ""),
  );
};

// The nearest ancestor of `from` whose text satisfies `test`.
export const upTo = (from: Element, test: (el: HTMLElement) => boolean): HTMLElement => {
  let el: HTMLElement | null = from as HTMLElement;
  while (el && !test(el)) el = el.parentElement;
  if (!el) throw new Error("no matching ancestor");
  return el;
};

// The innermost element whose text holds `text`.
export const innermost = (scope: HTMLElement, text: string): HTMLElement => {
  const all = Array.from(scope.querySelectorAll<HTMLElement>("*")).filter((el) =>
    el.textContent?.includes(text),
  );
  const leaf = all.find(
    (el) => !Array.from(el.children).some((c) => c.textContent?.includes(text)),
  );
  if (!leaf) throw new Error(`no element holds ${text}`);
  return leaf;
};

export const BRANDS = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;
