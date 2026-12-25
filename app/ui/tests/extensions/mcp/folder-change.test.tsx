import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../../workspace/helpers";
import { details, ext, freshFolder, jobResults, listResult, resetExtApi, server } from "./mocks";
import { checkNow, openDetails, renderPanel } from "./render";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./mocks")).createExtApiMock());

beforeEach(() => {
  resetApi();
  resetExtApi();
});

afterEach(() => {
  cleanup();
  document.getElementById("picker")?.remove();
});

const addPicker = () => {
  const picker = document.createElement("select");
  picker.id = "picker";
  document.body.append(picker);
  return picker;
};

const addButton = () => screen.getByRole("button", { name: "Add server" });

test("details are read again for a new folder and act on it alone", async () => {
  const a = freshFolder("a");
  const b = freshFolder("b");
  jobResults.set("job-list", listResult([server("tracker", "connected")]));
  jobResults.set("job-get:tracker", {
    ok: true,
    result: details("tracker", { scope: "local", inKeychain: true }),
  });
  const panel = renderPanel({ folder: a });
  await checkNow("tracker");
  const heading = await openDetails("tracker");
  await waitFor(() => expect(ext.extMcpGet).toHaveBeenCalledWith("tracker", a));
  await waitFor(() => expect(heading).toHaveFocus());

  panel.update({ folder: b });
  await waitFor(() => expect(ext.extMcpGet).toHaveBeenLastCalledWith("tracker", b));
  expect(ext.extMcpGet).toHaveBeenCalledTimes(2);
  await waitFor(() => expect(screen.getByRole("heading", { name: "tracker" })).toHaveFocus());
  fireEvent.click(await screen.findByRole("button", { name: "Remove server…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove tracker?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(ext.extMcpRemove).toHaveBeenCalledWith("tracker", "local", b, true));
});

test("details read again after a picker change leave focus on the picker", async () => {
  const picker = addPicker();
  jobResults.set("job-list", listResult([server("tracker", "connected")]));
  const panel = renderPanel({ folder: freshFolder("a") });
  await checkNow("tracker");
  await openDetails("tracker");
  picker.focus();
  panel.update({ folder: freshFolder("b") });
  await waitFor(() => expect(ext.extMcpGet).toHaveBeenCalledTimes(2));
  await screen.findByRole("heading", { name: "tracker" });
  expect(picker).toHaveFocus();
});

test("the add form closes on a folder change and the picker keeps focus", async () => {
  const picker = addPicker();
  const panel = renderPanel({ folder: freshFolder("a") });
  fireEvent.click(addButton());
  const name = await screen.findByRole("textbox", { name: /Name/ });
  fireEvent.change(name, { target: { value: "typed-name" } });
  picker.focus();

  panel.update({ folder: freshFolder("b") });
  await waitFor(() => expect(screen.queryByRole("textbox", { name: /Name/ })).toBeNull());
  expect(picker).toHaveFocus();
  fireEvent.click(addButton());
  expect(await screen.findByRole("textbox", { name: /Name/ })).toHaveValue("");
});
