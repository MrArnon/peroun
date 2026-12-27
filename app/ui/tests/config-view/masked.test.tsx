import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { NO_BYPASS_LINE } from "../../src/config/limits";
import { resetApi } from "../workspace/helpers";
import { overview, plain, row, settingsView } from "./fixtures";
import { configMocks, resetConfigApi } from "./mocks";
import { codeTexts, openTab, renderView, rowWith, section, textOf, waitRead } from "./render";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () => (await import("./mocks")).createConfigApiMock());

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
});

afterEach(() => {
  cleanup();
});

test("masked_and_bypass_values_show_their_lines", async () => {
  const status = row("statusLine.command", "user", {
    kind: "partly",
    text: "fake-status --token •••",
  });
  const mode = row("permissions.defaultMode", "user", plain("bypassPermissions"));
  const envModel = row("env.ANTHROPIC_MODEL", "local", plain("fake-env-model"));
  const model = row("model", "project", plain("fake-model-b"));
  configMocks.configOverview.mockResolvedValue(
    overview({
      settings: [
        settingsView("local", "cfg-3", [envModel]),
        settingsView("project", "cfg-2", [model]),
        settingsView("user", "cfg-1", [status, mode]),
      ],
      effective: [envModel, model, status, mode],
    }),
  );
  await renderView();
  await waitRead();
  await openTab("Settings");

  expect(textOf(section("Status line"))).toContain("fake-status --token •••");

  const permissions = section("Permissions");
  expect(codeTexts(permissions)).toContain("bypassPermissions");
  expect(textOf(permissions)).toContain(NO_BYPASS_LINE);
  expect(permissions.querySelectorAll("input:checked")).toHaveLength(0);

  const modelSection = section("Model");
  const codes = codeTexts(modelSection);
  expect(codes).toContain("env.ANTHROPIC_MODEL");
  expect(codes).toContain("model");
  const winner = rowWith(modelSection, "fake-env-model", ["from Local"]);
  expect(textOf(winner)).not.toContain("fake-model-b");
  expect(textOf(modelSection)).toMatch(/env\.ANTHROPIC_MODEL\b[^.;]*\bwins\b/);
  expect(textOf(modelSection)).not.toMatch(
    /(^|[^.\w])model\b[^.;]*\bwins over env\.ANTHROPIC_MODEL/,
  );
});
