import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { expect } from "vitest";
import { listeners } from "../workspace/helpers";

export const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  const view = render(<App />);
  await waitFor(() => expect(listeners.agentEvent).not.toBeNull());
  return view;
};

export const activity = () => within(screen.getByRole("navigation", { name: "Activity" }));

export const marker = () => activity().getByRole("button", { name: /^Plugins and MCP/ });

export const markerName = () => {
  let seen = "";
  activity().getByRole("button", {
    name: (name) => {
      if (!name.startsWith("Plugins and MCP")) return false;
      seen = name;
      return true;
    },
  });
  return seen;
};

export const ready = (
  sessionKey: string,
  cwd: string,
  mcpServers: { name: string; status: string; source?: string | null }[],
) =>
  act(() => {
    listeners.agentEvent?.({
      sessionKey,
      event: {
        kind: "ready",
        agentSessionId: `agent-${sessionKey}`,
        model: "m",
        permissionMode: "default",
        cwd,
        mcpServers,
        slashCommands: [],
      },
    });
  });

export const closed = (sessionKey: string) =>
  act(() => {
    listeners.agentEvent?.({
      sessionKey,
      event: { kind: "closed", reason: "agent process exited" },
    });
  });

// The marker's tooltip: its title, its description, or the tooltip it shows on hover.
export const tooltipOf = (el: HTMLElement): string | null => {
  const title = el.getAttribute("title");
  if (title) return title;
  const ids = el.getAttribute("aria-describedby");
  if (ids) {
    const text = ids
      .split(/\s+/)
      .map((id) => document.getElementById(id)?.textContent ?? "")
      .join(" ")
      .trim();
    if (text) return text;
  }
  fireEvent.mouseEnter(el);
  fireEvent.mouseOver(el);
  fireEvent.focus(el);
  const tip = screen.queryByRole("tooltip")?.textContent ?? null;
  fireEvent.mouseLeave(el);
  fireEvent.blur(el);
  return tip;
};

export const expectMarker = (name: string) => {
  const button = activity().getByRole("button", { name });
  expect(tooltipOf(button)).toBe(name);
  return button;
};

export const sidebar = () => screen.getByRole("complementary", { name: "Plugins and MCP" });

export const sections = async () =>
  within(sidebar()).findByRole("tablist", { name: "Plugins and MCP sections" });

export const tabs = async () => within(await sections()).getAllByRole("tab");

export const selectedTab = async () => {
  const all = await tabs();
  const picked = all.filter((t) => t.getAttribute("aria-selected") === "true");
  expect(picked).toHaveLength(1);
  return picked[0];
};

export const mcpTab = async () => (await tabs())[1];
