import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { MarketplacesPanel } from "../../../src/extensions/marketplaces/MarketplacesPanel";
import { resetApi } from "../../workspace/helpers";
import {
  callsOf,
  emitChanged,
  expectNoBrand,
  ext,
  type FakeJobs,
  fail,
  fakeJobs,
  handlers,
  type Marketplace,
  ok,
  resetExtApi,
  toasted,
} from "./helpers";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

let jobs: FakeJobs;

beforeEach(() => {
  resetApi();
  resetExtApi();
  jobs = fakeJobs();
});

afterEach(cleanup);

const props = (over: Partial<PanelProps> = {}): PanelProps => ({
  folder: null,
  jobs: jobs as unknown as PanelProps["jobs"],
  visible: true,
  onOpenTerminal: vi.fn(),
  ...over,
});

const tick = () => act(async () => {});

const lastAction = () => {
  const calls = callsOf("extMarketplaceAction");
  return calls[calls.length - 1][0];
};

const rowFor = (name: string) => {
  const update = screen.getByRole("button", { name: `Update ${name}` });
  let node: HTMLElement | null = update.closest("li");
  if (!node) {
    node = update;
    while (node.parentElement && !(node.textContent ?? "").includes(name)) {
      node = node.parentElement;
    }
  }
  return node as HTMLElement;
};

const MARKETS: Marketplace[] = [
  { name: "example-market", source: "owner/repo", kind: "gitHub", plugins: 12 },
  { name: "local-dev", source: "/work/market", kind: "directory", plugins: null },
  { name: "web-market", source: "https://example.invalid/m.json", kind: "url", plugins: 1 },
];

test("marketplace_add_form", async () => {
  handlers.extMarketplaceAction = (req: { action: string; source?: string }) =>
    req.source === "-x" ? fail("invalidInput", "not a valid source") : ok({ message: "Added" });
  const { container } = render(<MarketplacesPanel {...props()} />);
  await waitFor(() => expect(ext.extMarketplaces).toHaveBeenCalledTimes(1));

  const field = screen.getByLabelText("Source") as HTMLInputElement;
  expect(field).toHaveAttribute("placeholder", "owner/repo, a git URL, a folder, or an https URL");
  expect(
    screen.getByText(/Adding downloads the marketplace with the agent.s tools\./),
  ).toBeInTheDocument();
  expectNoBrand(container);

  fireEvent.change(field, { target: { value: "-x" } });
  fireEvent.click(screen.getByRole("button", { name: "Add" }));
  await waitFor(() => expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(1));
  expect(lastAction()).toEqual({ action: "add", source: "-x" });
  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent("not a valid source");
  expect(field.value).toBe("-x");

  fireEvent.change(field, { target: { value: "owner/repo" } });
  fireEvent.click(screen.getByRole("button", { name: "Add" }));
  await waitFor(() => expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(2));
  expect(lastAction()).toEqual({ action: "add", source: "owner/repo" });
  await waitFor(() => expect(field.value).toBe(""));

  emitChanged("marketplaces");
  await waitFor(() => expect(ext.extMarketplaces).toHaveBeenCalledTimes(2));
  emitChanged("mcp");
  await tick();
  expect(ext.extMarketplaces).toHaveBeenCalledTimes(2);
});

test("marketplace_remove_asks_in_the_core", async () => {
  handlers.extMarketplaces = () => ok(MARKETS);
  handlers.extMarketplaceAction = (req: { action: string }) =>
    req.action === "remove" ? fail("declined", "Cancelled") : ok({ message: "Updated" });
  const { container } = render(<MarketplacesPanel {...props()} />);
  await screen.findByRole("button", { name: "Update example-market" });

  const github = rowFor("example-market");
  expect(github).toHaveTextContent("GitHub");
  expect(github).toHaveTextContent("owner/repo");
  expect(github).toHaveTextContent("12 plugins");
  const folder = rowFor("local-dev");
  expect(folder).toHaveTextContent("Folder");
  expect(folder).toHaveTextContent("/work/market");
  expect(folder.textContent).not.toMatch(/plugins?\b/);
  const web = rowFor("web-market");
  expect(web).toHaveTextContent("Web address");
  expect(web).toHaveTextContent("https://example.invalid/m.json");
  expect(web.textContent).toMatch(/\b1 plugin(?!s)/);
  expect(container.querySelector("a")).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "More actions for example-market" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Remove…" }));
  await waitFor(() => expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(1));
  expect(lastAction()).toEqual({ action: "remove", name: "example-market" });
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.queryByRole("alertdialog")).toBeNull();
  await waitFor(() => expect(toasted(jobs, "Cancelled")).toBe(true));
  expect(screen.queryByRole("dialog")).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Update example-market" }));
  await waitFor(() => expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(2));
  expect(lastAction()).toEqual({ action: "update", name: "example-market" });

  fireEvent.click(screen.getByRole("button", { name: "Update all" }));
  await waitFor(() => expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(3));
  const all = lastAction() as Record<string, unknown>;
  expect(all).toEqual({ action: "update" });
  expect(all.name).toBeUndefined();
});
