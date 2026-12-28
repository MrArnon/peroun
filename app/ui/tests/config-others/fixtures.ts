import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, vi } from "vitest";
import type { OtherAgents, OtherText } from "../../src/config/types";
import { configMocks } from "../config-view/mocks";

export const READ_ONLY_LINE = "Read-only. Peroun shows these files; each agent reads them itself.";
export const NOTE = "This agent does not document its configuration files";

export const AGENTS: OtherAgents = {
  agents: [
    {
      id: "gemini",
      installed: true,
      note: null,
      files: [
        {
          id: "oth-1",
          level: "user",
          label: "Fake user settings",
          path: "/home/fake/.gemini/settings.json",
          exists: true,
          bytes: 2048,
          problem: null,
        },
        {
          id: "oth-2",
          level: "system",
          label: "Fake system settings",
          path: "/fake/system/gemini-cli/settings.json",
          exists: false,
          bytes: null,
          problem: null,
        },
      ],
    },
    { id: "fake-agent-two", installed: false, note: NOTE, files: [] },
  ],
};

export const RLO = "\u202E";
export const TAG = String.fromCodePoint(0xe0041);
export const HTML = "<img src=x onerror=alert(1)>";

export const TEXT: OtherText = {
  text: `{\n  "fakeKey": "${HTML}",\n  "apiKey": "•••",\n  "name": "${RLO}gnp.fake${TAG}"\n}\n`,
  masked: 3,
  cut: true,
};

export const setUpOthers = () => {
  configMocks.configPluginItems = vi.fn().mockResolvedValue({ items: [], hooks: [], status: null });
  configMocks.configOtherAgents = vi.fn().mockResolvedValue(AGENTS);
  configMocks.configOtherText = vi.fn().mockResolvedValue(TEXT);
};

export const openOthers = async () => {
  const tab = screen.getByRole("tab", { name: "Other agents" });
  fireEvent.click(tab);
  await waitFor(() => expect(tab).toHaveAttribute("aria-selected", "true"));
  return screen.getByRole("tabpanel");
};
