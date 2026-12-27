import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";

const loads = vi.hoisted(() => ({ agents: 0 }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/editor/lsp/LanguageSettings", () => {
  const LanguageSettings = () => <p>Fake language settings</p>;
  return { LanguageSettings, default: LanguageSettings };
});
vi.mock("../../src/agents/AgentSettings", () => {
  loads.agents++;
  const AgentSettings = () => <p>Fake agent settings</p>;
  return { AgentSettings, default: AgentSettings };
});

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(cleanup);

test("agent_settings_is_lazy", async () => {
  const { SettingsView } = await import("../../src/workspace/SettingsView");
  expect(loads.agents).toBe(0);
  render(<SettingsView />);
  expect(await screen.findByText("Fake agent settings")).toBeInTheDocument();
  expect(loads.agents).toBe(1);
  const languages = await screen.findByText("Fake language settings");
  const agents = screen.getByText("Fake agent settings");
  expect(languages.compareDocumentPosition(agents) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});
