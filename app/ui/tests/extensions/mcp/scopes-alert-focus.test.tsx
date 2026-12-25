import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../../workspace/helpers";
import {
  deferred,
  freshFolder,
  jobResults,
  listResult,
  type Outcome,
  resetExtApi,
  server,
} from "./mocks";
import { checkNow, openMenu, renderPanel, rowOf } from "./render";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./mocks")).createExtApiMock());

beforeEach(() => {
  resetApi();
  resetExtApi();
});

afterEach(() => {
  cleanup();
});

// Resolves in the microtask after the commit that adds the element, before React's next task.
const added = (find: () => Element | null) =>
  new Promise<HTMLElement>((resolve) => {
    const watch = new MutationObserver(() => {
      const el = find();
      if (!el) return;
      watch.disconnect();
      resolve(el as HTMLElement);
    });
    watch.observe(document.body, { childList: true, subtree: true });
  });

test("dismiss pressed as soon as the several-scopes alert shows returns focus to the row", async () => {
  const removed = deferred<Outcome>();
  jobResults.set("job-list", listResult([server("srv-quick", "connected")]));
  jobResults.set("job-remove", removed.promise);
  renderPanel({ folder: freshFolder() });
  await checkNow("srv-quick");
  fireEvent.click(within(await openMenu("srv-quick")).getByRole("menuitem", { name: "Remove…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-quick?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  const shown = added(() => rowOf("srv-quick").querySelector('[role="alert"]'));
  removed.resolve({ ok: false, error: { code: "manyScopes", message: "Set up twice." } });
  const alert = await shown;
  fireEvent.click(within(alert).getByRole("button", { name: "Dismiss" }));
  await waitFor(() => expect(within(rowOf("srv-quick")).queryByRole("alert")).toBeNull());
  await new Promise((r) => setTimeout(r, 20));
  expect(within(rowOf("srv-quick")).getByRole("button", { name: "srv-quick" })).toHaveFocus();
});
