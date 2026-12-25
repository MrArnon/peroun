import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../../workspace/helpers";
import { ext, freshFolder, resetExtApi } from "./mocks";
import { renderPanel } from "./render";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./mocks")).createExtApiMock());

beforeEach(() => {
  resetApi();
  resetExtApi();
});

afterEach(cleanup);

const type = (el: Element, value: string) => fireEvent.change(el, { target: { value } });

const openForm = async () => {
  fireEvent.click(screen.getByRole("button", { name: "Add server" }));
  await screen.findByRole("heading", { name: "Add an MCP server" });
  type(screen.getAllByRole("textbox", { name: /name/i })[0], "demo-retype");
};

const submit = () => {
  const buttons = screen.getAllByRole("button", { name: "Add server" });
  fireEvent.click(buttons[buttons.length - 1]);
};

const refuse = (message: string) =>
  ext.extMcpAdd.mockRejectedValueOnce({ code: "invalidInput", message });

test("a failed add says the cleared values must be entered again", async () => {
  renderPanel({ folder: freshFolder() });
  await openForm();
  type(screen.getByRole("textbox", { name: "Program" }), "npx");
  fireEvent.click(screen.getByRole("button", { name: "Add variable" }));
  type(screen.getByLabelText("Value 1"), "fake-value-1");
  refuse("That name is not valid");
  submit();
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "That name is not valid. Enter the values again.",
  );
});

test("a failed add with no values typed shows the error alone", async () => {
  renderPanel({ folder: freshFolder() });
  await openForm();
  type(screen.getByRole("textbox", { name: "Program" }), "npx");
  refuse("That name is not valid.");
  submit();
  expect((await screen.findByRole("alert")).textContent).toBe("That name is not valid.");
});

test("a failed JSON add says to paste the JSON again", async () => {
  renderPanel({ folder: freshFolder() });
  await openForm();
  fireEvent.click(screen.getByRole("button", { name: "Paste JSON" }));
  type(screen.getByRole("textbox", { name: "Server JSON" }), '{"command":"npx"}');
  refuse("The JSON is not a server.");
  submit();
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "The JSON is not a server. Paste the JSON again.",
  );
});
