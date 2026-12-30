import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { onPlatform } from "../p9-open-with/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import {
  findLink,
  resetViewerApi,
  say,
  seed,
  settle,
  shownSlot,
  tabs,
} from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";
import {
  askedPaths,
  BETA,
  DOTS,
  HOME_TODAY,
  OUTSIDE,
  REPORT,
  SPACED,
  tooltipOf,
  useFakeCore,
  WEEKLY,
} from "./helpers";

const touched = vi.hoisted(() => ({ touchedFiles: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("../viewer-routing/helpers")).viewerSlotMock(),
);
vi.mock("../../src/changes/touched", () => touched);

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

beforeEach(async () => {
  resetApi();
  resetViewerApi();
  useFakeCore();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  const { touchedMock } = await import("../viewer-routing/helpers");
  touched.touchedFiles.mockReset().mockImplementation(touchedMock().touchedFiles);
  mocks.openWithPick = vi.fn().mockResolvedValue({ outcome: "opened" });
  onPlatform("mac");
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const reply = async (text: string) => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  say("k1", text);
  return pane as HTMLElement;
};

const backToChat = (pane: HTMLElement) => {
  const [chat, ...rest] = tabs(pane);
  if (chat && rest.length > 0) fireEvent.click(chat);
};

const opens = async (pane: HTMLElement, label: string, path: string) => {
  backToChat(pane);
  const before = mocks.viewerOpen.mock.calls.length;
  fireEvent.click(await findLink(pane, label));
  await waitFor(() => expect(mocks.viewerOpen.mock.calls.length).toBeGreaterThan(before));
  expect(mocks.viewerOpen.mock.calls[before]?.[0]).toBe(path);
};

const noLink = (pane: HTMLElement, name: string | RegExp) =>
  expect(within(pane).queryByRole("link", { name })).not.toBeInTheDocument();

test("markdown_links_with_file_targets_open", async () => {
  const pane = await reply(
    [
      `See [Report](${REPORT}), [Today](~/work/today.md), [Weekly](file://${WEEKLY}),`,
      `[Local](file://localhost${WEEKLY}) and [Summary](reports/summary.md).`,
    ].join(" "),
  );

  await opens(pane, "Report", REPORT);
  await waitFor(() => expect(tabs(pane)).toHaveLength(2));
  const slot = await shownSlot(REPORT);
  expect(slot.dataset.line).toBe("none");
  expect(mocks.openPath).not.toHaveBeenCalled();

  await opens(pane, "Today", HOME_TODAY);
  await opens(pane, "Weekly", WEEKLY);
  await opens(pane, "Local", WEEKLY);
  await opens(pane, "Summary", "/r/reports/summary.md");
  expect(askedPaths()).toContain("~/work/today.md");
  expect(askedPaths().some((p) => p.startsWith("file:"))).toBe(false);
  expect(mocks.openPath).not.toHaveBeenCalled();
});

test("labels_stay_the_link_text", async () => {
  const pane = await reply(
    `Read [the **weekly** report](${WEEKLY}) and [notes](file://${encodeURI(SPACED)}).`,
  );

  const link = await findLink(pane, "the weekly report");
  expect(link.textContent).toBe("the weekly report");
  expect(link.querySelector("strong")?.textContent).toBe("weekly");
  expect(within(pane).queryByText(WEEKLY)).not.toBeInTheDocument();
  expect(tooltipOf(link)).toContain(WEEKLY);

  const notes = await findLink(pane, "notes");
  expect(notes.textContent).toBe("notes");
  expect(tooltipOf(notes)).toContain(SPACED);
  expect(tooltipOf(notes)).not.toContain("%20");
  await opens(pane, "notes", SPACED);
});

test("file_urls_in_text_link", async () => {
  const url = `file://${REPORT}`;
  const pane = await reply(`Saved to ${url}. Also file://localhost${BETA}:42 for the fake bug.`);

  const link = await findLink(pane, url);
  expect(link.textContent).toBe(url);
  await opens(pane, url, REPORT);
  await waitFor(() => expect(tabs(pane)).toHaveLength(2));

  await opens(pane, `file://localhost${BETA}:42`, BETA);
  const slot = await shownSlot(BETA);
  expect(slot.dataset.line).toBe("42");
  expect(askedPaths().some((p) => p.startsWith("file:"))).toBe(false);
});

test("percent_escapes_are_decoded_once", async () => {
  const pane = await reply(
    "Two files: [A](reports/a%20b.md), [B](reports/a%2520b.md) and [C](file:///k/notes/a%20b.md).",
  );

  await opens(pane, "A", "/r/reports/a b.md");
  await opens(pane, "B", "/r/reports/a%20b.md");
  await opens(pane, "C", SPACED);
  expect(askedPaths()).toContain("reports/a%20b.md");
  expect(askedPaths().some((p) => p.includes("%25"))).toBe(false);
});

test("escaped_separators_refuse_the_target", async () => {
  const pane = await reply(
    [
      "[S](reports%2Fsecret.md), [T](file:///r/reports%5Csecret.md),",
      "[N](/r/reports/a%00secret.md) and [ok](src/beta.ts).",
    ].join(" "),
  );

  await findLink(pane, "ok");
  await settle();
  for (const name of ["S", "T", "N"]) noLink(pane, name);
  expect(within(pane).getAllByText("S").length).toBeGreaterThan(0);
  expect(askedPaths().some((p) => p.includes("secret"))).toBe(false);
});

test("angle_targets_keep_spaces", async () => {
  const pane = await reply(
    "See [Spaced](<reports/a b.md>), [Url](<file:///k/notes/a b.md>) and [r](/r/reports/a b.md).",
  );

  await opens(pane, "Spaced", "/r/reports/a b.md");
  await opens(pane, "Url", SPACED);
  await settle();
  noLink(pane, "r");
});

test("line_suffixes_are_taken_off", async () => {
  const pane = await reply(
    `Bugs: [Beta](${BETA}#L42-L50), [Gamma](file://${BETA}:7:3) and [Delta](src/beta.ts#L9C2).`,
  );

  await opens(pane, "Beta", BETA);
  expect((await shownSlot(BETA)).dataset.line).toBe("42");

  await opens(pane, "Gamma", BETA);
  await waitFor(async () => expect((await shownSlot(BETA)).dataset.line).toBe("7"));

  await opens(pane, "Delta", BETA);
  await waitFor(async () => expect((await shownSlot(BETA)).dataset.line).toBe("9"));
});

test("names_with_double_dots_link", async () => {
  const pane = await reply(
    `Saved reports/${DOTS} and [Record](reports/${DOTS}) and [Notes](/r/notes.v2.final.md).`,
  );

  await opens(pane, `reports/${DOTS}`, REPORT);
  await opens(pane, "Record", REPORT);
  await opens(pane, "Notes", "/r/notes.v2.final.md");
});

test("other_schemes_stay_inert", async () => {
  const pane = await reply(
    [
      "[Site](https://example.test/reports/a.md), [Mail](mailto:fake@example.test),",
      "[Script](javascript:alert(1)), [Data](data:text/html,fake), <https://example.test/page>",
      "and [ok](src/beta.ts).",
    ].join(" "),
  );

  await findLink(pane, "ok");
  await settle();
  for (const name of ["Site", "Mail", "Script", "Data", /example\.test/]) noLink(pane, name);
  expect(within(pane).getAllByText(/Site/).length).toBeGreaterThan(0);
  const hrefs = [...pane.querySelectorAll("a[href]")].map((a) => a.getAttribute("href") ?? "");
  expect(hrefs.some((h) => /^(https?|mailto|javascript|data):/i.test(h))).toBe(false);
  expect(askedPaths().some((p) => /example\.test|javascript|mailto|data:/.test(p))).toBe(false);
  expect(mocks.openPath).not.toHaveBeenCalled();
  expect(mocks.viewerOpen).not.toHaveBeenCalled();
});

test("the_link_menu_works_on_target_links", async () => {
  const pane = await reply(`The [Report](${REPORT}) is ready.`);
  const link = await findLink(pane, "Report");

  fireEvent.contextMenu(link, { clientX: 40, clientY: 60 });
  const menu = await screen.findByRole("menu", {}, { timeout: 3000 });
  const names = within(menu)
    .getAllByRole("menuitem")
    .map((i) => i.textContent ?? "");
  for (const want of ["Open in Peroun", "Open in the default app", "Show in folder", "Copy path"]) {
    expect(
      names.some((n) => n.includes(want)),
      want,
    ).toBe(true);
  }
  expect(menu.textContent).toContain(REPORT);
  expect(mocks.openPath).not.toHaveBeenCalled();

  fireEvent.click(within(menu).getByRole("menuitem", { name: /Open in Peroun/ }));
  await waitFor(() => expect(mocks.viewerOpen).toHaveBeenCalledWith(REPORT));
  await waitFor(() => expect(tabs(pane)).toHaveLength(2));

  backToChat(pane);
  fireEvent.contextMenu(await findLink(pane, "Report"));
  const again = await screen.findByRole("menu", {}, { timeout: 3000 });
  const before = mocks.viewerOpen.mock.calls.length;
  fireEvent.click(within(again).getByRole("menuitem", { name: /Open in the default app/ }));
  await waitFor(() => expect(mocks.viewerOpenDefault).toHaveBeenCalledTimes(1));
  expect(mocks.viewerOpen.mock.calls[before]).toEqual([REPORT]);
  expect(mocks.openPath).not.toHaveBeenCalled();
});

test("outside_paths_stay_text", async () => {
  const pane = await reply(
    `See [Elsewhere](${OUTSIDE}) and file://${OUTSIDE} and [ok](src/beta.ts).`,
  );

  await findLink(pane, "ok");
  await waitFor(() => expect(askedPaths()).toContain(OUTSIDE));
  noLink(pane, "Elsewhere");
  noLink(pane, `file://${OUTSIDE}`);

  await waitFor(
    () => expect(within(pane).getAllByText(/\(outside your folders\)/).length).toBeGreaterThan(0),
    { timeout: 3000 },
  );
  expect(within(pane).getAllByText(/Elsewhere/).length).toBeGreaterThan(0);
  const code = [...pane.querySelectorAll("code")].map((c) => c.textContent ?? "");
  expect(code).toContain(OUTSIDE);
  expect(mocks.viewerOpen).not.toHaveBeenCalled();
  expect(mocks.openPath).not.toHaveBeenCalled();
});

const revealedOrHandedToTheCore = (path: string) =>
  [...mocks.revealPath.mock.calls, ...mocks.openPath.mock.calls].some((c) => c[0] === path);

test.each([
  ["mac", { metaKey: true }, ["/r/tools/run.sh", "/r/Fake.app"]],
  ["windows", { ctrlKey: true }, ["/r/tools/setup.ps1", "/r/tools/start.lnk"]],
] as const)("modified_clicks_reveal_programs (%s)", async (platform, keys, paths) => {
  onPlatform(platform);
  const [first, second] = paths;
  const pane = await reply(`Run [Tool](${first}) or [Other](${second}).`);

  fireEvent.click(await findLink(pane, "Tool"), keys);
  await waitFor(() => expect(revealedOrHandedToTheCore(first)).toBe(true));
  fireEvent.click(await findLink(pane, "Other"), keys);
  await waitFor(() => expect(revealedOrHandedToTheCore(second)).toBe(true));
  await settle();

  expect(mocks.viewerOpen).not.toHaveBeenCalled();
  expect(mocks.viewerOpenDefault).not.toHaveBeenCalled();
  expect(mocks.openWithPick).not.toHaveBeenCalled();
  expect(tabs(pane)).toHaveLength(1);
});
