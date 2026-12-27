import { cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";
import { overview, plain, row, settingsView, TEXT_SECRET_FILE } from "./fixtures";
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

test("settings_tab_shows_winners_and_overridden", async () => {
  configMocks.configOverview.mockResolvedValue(
    overview({
      settings: [
        settingsView("project", "cfg-2", [
          row("model", "project", plain("fake-model-b")),
          row("permissions.allow", "project", plain(["Bash(fake-a:*)"])),
        ]),
        settingsView("user", "cfg-1", [
          row("model", "user", plain("fake-model-a"), true),
          row("permissions.allow", "user", plain(["Read(/fake/**)"])),
        ]),
      ],
      effective: [row("model", "project", plain("fake-model-b"))],
    }),
  );
  await renderView();
  await waitRead();
  await openTab("Settings");

  const model = section("Model");
  const winner = rowWith(model, "fake-model-b", ["from Project"]);
  expect(textOf(winner)).not.toContain("fake-model-a");
  expect(textOf(model)).toContain("User sets fake-model-a; overridden");
  expect(codeTexts(model)).toContain("fake-model-a");

  const permissions = section("Permissions");
  const projectEntry = rowWith(permissions, "Bash(fake-a:*)", [/Project|User/]);
  expect(textOf(projectEntry)).toContain("Project");
  expect(textOf(projectEntry)).not.toContain("Read(/fake/**)");
  const userEntry = rowWith(permissions, "Read(/fake/**)", [/Project|User/]);
  expect(textOf(userEntry)).toContain("User");
  expect(textOf(userEntry)).not.toContain("Bash(fake-a:*)");
});

test("other_keys_are_listed_masked", async () => {
  const base = overview();
  configMocks.configOverview.mockResolvedValue(
    overview({
      levels: base.levels.map((l) => (l.level === "local" ? { ...l, items: [] } : l)),
      settings: [
        settingsView("local", null, []),
        settingsView("project", "cfg-2", [row("fakeFlag", "project", plain(true))]),
        settingsView("user", "cfg-1", [row("fakeToken", "user", { kind: "hidden" })], {
          secret: true,
        }),
      ],
    }),
  );
  configMocks.configOpen.mockResolvedValue("/fake/alpha/.agent/settings.json");
  const { openEditor } = await renderView();
  await waitRead();
  await openTab("Settings");

  const other = section("Other keys");
  expect(codeTexts(other)).toEqual(expect.arrayContaining(["fakeToken", "fakeFlag"]));
  const hidden = rowWith(other, "fakeToken", ["Hidden"]);
  expect(textOf(hidden)).toContain("User");
  expect(textOf(hidden)).not.toContain("fakeFlag");

  const asText = within(other).getAllByRole("button", { name: /Open as text/ });
  expect(asText).toHaveLength(1);
  expect(within(other).getAllByText(/holds values that look like secrets/)).toHaveLength(1);
  expect(textOf(other)).toContain(TEXT_SECRET_FILE);

  fireEvent.click(asText[0] as HTMLElement);
  await waitFor(() => expect(configMocks.configOpen).toHaveBeenCalledWith("cfg-2"));
  await waitFor(() => expect(openEditor).toHaveBeenCalledWith("/fake/alpha/.agent/settings.json"));
});
