import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../../workspace/helpers";
import {
  deferred,
  ext,
  freshFolder,
  jobResults,
  type Outcome,
  resetExtApi,
  toastMessages,
} from "./mocks";
import { BRANDS, renderPanel, upTo } from "./render";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./mocks")).createExtApiMock());

beforeEach(() => {
  resetApi();
  resetExtApi();
});

afterEach(() => {
  cleanup();
});

const FORM_TITLE = "Add an MCP server";

const openForm = async () => {
  fireEvent.click(screen.getByRole("button", { name: "Add server" }));
  await screen.findByRole("heading", { name: FORM_TITLE });
  expect(screen.getByRole("button", { name: "Back to MCP servers" })).toBeInTheDocument();
};

const type = (el: Element, value: string) => fireEvent.change(el, { target: { value } });

const serverName = () => screen.getAllByRole("textbox", { name: /name/i })[0];

const submit = () => {
  const buttons = screen.getAllByRole("button", { name: "Add server" });
  fireEvent.click(buttons[buttons.length - 1]);
};

const valueInputs = () =>
  Array.from(document.querySelectorAll<HTMLInputElement>('input[type="password"]'));

const TEXT_INPUT = 'input:not([type]), input[type="text"]';

const pairRow = (value: HTMLInputElement) =>
  upTo(value, (el) => el.querySelector(TEXT_INPUT) !== null);

const pairName = (value: HTMLInputElement) =>
  pairRow(value).querySelector(TEXT_INPUT) as HTMLInputElement;

const expectSecretField = (input: HTMLInputElement) => {
  expect(input).toHaveAttribute("type", "password");
  expect(input).toHaveAttribute("autocomplete", "off");
};

const expectNoFragment = (secret: string) => {
  const html = document.body.innerHTML;
  const fields = Array.from(
    document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>("input, textarea"),
  ).map((el) => el.value);
  for (const piece of [secret, secret.slice(0, 8), secret.slice(-8)]) {
    expect(html).not.toContain(piece);
    for (const value of fields) expect(value).not.toContain(piece);
  }
};

test("add_form_stdio_args_one_per_line", async () => {
  const folder = freshFolder();
  renderPanel({ folder });
  await openForm();
  fireEvent.click(screen.getByRole("radio", { name: "Local program" }));
  type(serverName(), "demo-new");
  type(screen.getByRole("textbox", { name: "Program" }), "npx");
  type(screen.getByRole("textbox", { name: "Arguments" }), "-y\r\nexample-server\n\n");

  const addVariable = screen.getByRole("button", { name: "Add variable" });
  fireEvent.click(addVariable);
  fireEvent.click(addVariable);
  fireEvent.click(addVariable);
  expect(valueInputs()).toHaveLength(3);
  const [first, second, third] = valueInputs();
  type(pairName(first), "API_TOKEN");
  type(first, "fake-token-1234");
  type(pairName(second), "OTHER_KEY");
  type(second, "sk-test-0000");
  type(pairName(third), "DROPPED");
  type(third, "fake-pass-long");
  fireEvent.click(within(pairRow(third)).getByRole("button", { name: /remove/i }));
  await waitFor(() => expect(valueInputs()).toHaveLength(2));

  expect(screen.getByText(/Values are kept in the system keychain\./)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("radio", { name: "You, everywhere" }));
  expect(document.body.textContent).not.toMatch(BRANDS);
  submit();

  await waitFor(() => expect(ext.extMcpAdd).toHaveBeenCalledTimes(1));
  const req = ext.extMcpAdd.mock.calls[0][0] as Record<string, unknown>;
  expect(req).toMatchObject({ name: "demo-new", scope: "user" });
  expect(req.server).toEqual({
    kind: "stdio",
    command: "npx",
    args: ["-y", "example-server"],
    env: [
      { name: "API_TOKEN", value: "fake-token-1234" },
      { name: "OTHER_KEY", value: "sk-test-0000" },
    ],
  });
  expect(JSON.stringify(req)).not.toContain("fake-pass-long");
});

test("add_form_http_headers", async () => {
  const folder = freshFolder();
  const panel = renderPanel({ folder });
  await openForm();
  fireEvent.click(screen.getByRole("radio", { name: "Web address (HTTP)" }));
  expect(screen.queryByRole("textbox", { name: "Program" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Add variable" })).toBeNull();
  type(serverName(), "demo-web");
  type(screen.getByRole("textbox", { name: "URL" }), "https://h.example.invalid/mcp");
  fireEvent.click(screen.getByRole("button", { name: "Add header" }));
  const [value] = valueInputs();
  expectSecretField(value);
  expect(value.value).toBe("");
  type(pairName(value), "Authorization");
  type(value, "Bearer fake-token-1234");
  fireEvent.click(screen.getByRole("radio", { name: "Everyone in this folder" }));
  submit();

  await waitFor(() => expect(ext.extMcpAdd).toHaveBeenCalledTimes(1));
  expect(ext.extMcpAdd.mock.calls[0][0]).toEqual({
    name: "demo-web",
    scope: "project",
    folder,
    server: {
      kind: "http",
      url: "https://h.example.invalid/mcp",
      headers: [{ name: "Authorization", value: "Bearer fake-token-1234" }],
    },
  });
  await waitFor(() => expect(screen.queryByRole("heading", { name: FORM_TITLE })).toBeNull());
  expect(toastMessages(panel.toast)).toContain("Added demo-web");

  await openForm();
  fireEvent.click(screen.getByRole("radio", { name: "Web address (SSE)" }));
  type(serverName(), "demo-events");
  type(screen.getByRole("textbox", { name: "URL" }), "https://h.example.invalid/events");
  fireEvent.click(screen.getByRole("radio", { name: "You, in this folder" }));
  submit();
  await waitFor(() => expect(ext.extMcpAdd).toHaveBeenCalledTimes(2));
  expect(ext.extMcpAdd.mock.calls[1][0]).toMatchObject({
    name: "demo-events",
    scope: "local",
    folder,
    server: { kind: "sse", url: "https://h.example.invalid/events", headers: [] },
  });
  panel.unmount();

  // Everywhere offers only the user scope.
  renderPanel({ folder: null });
  await openForm();
  expect(screen.getByRole("radio", { name: "You, everywhere" })).toBeEnabled();
  for (const label of ["Everyone in this folder", "You, in this folder"]) {
    const radio = screen.getByRole("radio", { name: label });
    expect(radio).toBeDisabled();
    expect(radio).toHaveAccessibleDescription(/Choose a folder first/);
  }
});

test("secret_fields_are_password_inputs", async () => {
  const folder = freshFolder();
  const panel = renderPanel({ folder });
  await openForm();
  fireEvent.click(screen.getByRole("radio", { name: "Local program" }));
  type(serverName(), "demo-secret");
  type(screen.getByRole("textbox", { name: "Program" }), "npx");
  fireEvent.click(screen.getByRole("button", { name: "Add variable" }));
  const [field] = valueInputs();
  expectSecretField(field);
  expect(field.value).toBe("");
  expect(screen.queryByRole("button", { name: /show/i })).toBeNull();
  expect(screen.queryByRole("checkbox", { name: /show/i })).toBeNull();
  type(pairName(field), "API_TOKEN");
  type(field, "fake-token-1234");

  // A refused request keeps the form but not the value.
  ext.extMcpAdd.mockRejectedValueOnce({ code: "invalidInput", message: "That name is not valid." });
  submit();
  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent("That name is not valid.");
  await waitFor(() => expect(valueInputs()[0].value).toBe(""));
  expectSecretField(valueInputs()[0]);
  expect(serverName()).toHaveValue("demo-secret");
  expect(screen.getByRole("textbox", { name: "Program" })).toHaveValue("npx");
  expect(pairName(valueInputs()[0])).toHaveValue("API_TOKEN");
  expect(screen.getByRole("heading", { name: FORM_TITLE })).toBeInTheDocument();
  expectNoFragment("fake-token-1234");

  // A request in flight has already let go of the value.
  type(valueInputs()[0], "fake-pass-long-enough");
  const pending = deferred<Outcome>();
  jobResults.set("job-add", pending.promise);
  submit();
  await waitFor(() => expect(ext.extMcpAdd).toHaveBeenCalledTimes(2));
  const sent = ext.extMcpAdd.mock.calls[1][0] as { server: { env: unknown[] } };
  expect(sent.server.env).toEqual([{ name: "API_TOKEN", value: "fake-pass-long-enough" }]);
  await waitFor(() => expect(valueInputs()[0].value).toBe(""));
  expectNoFragment("fake-pass-long-enough");

  pending.resolve({ ok: true, result: { message: "Added MCP server demo-secret" } });
  await waitFor(() => expect(screen.queryByRole("heading", { name: FORM_TITLE })).toBeNull());
  expect(toastMessages(panel.toast)).toContain("Added demo-secret");
  expect(valueInputs()).toHaveLength(0);
  expectNoFragment("fake-pass-long-enough");
  expectNoFragment("fake-token-1234");
});

test("paste_json_mode", async () => {
  const folder = freshFolder();
  const panel = renderPanel({ folder });
  await openForm();
  type(serverName(), "demo-json");
  fireEvent.click(screen.getByRole("button", { name: "Paste JSON" }));
  const box = screen.getByRole("textbox", { name: "Server JSON" });
  expect(screen.queryByRole("textbox", { name: "Program" })).toBeNull();
  expect(valueInputs()).toHaveLength(0);
  const json =
    '{"command":"npx","args":["-y","example-server"],"env":{"API_TOKEN":"fake-token-1234"}}';
  type(box, json);
  fireEvent.click(screen.getByRole("radio", { name: "You, everywhere" }));
  jobResults.set("job-add", {
    ok: false,
    error: { code: "declined", message: "The request was declined." },
  });
  submit();

  await waitFor(() => expect(ext.extMcpAdd).toHaveBeenCalledTimes(1));
  const req = ext.extMcpAdd.mock.calls[0][0] as Record<string, unknown>;
  expect(req).toMatchObject({ name: "demo-json", scope: "user" });
  expect(req.server).toEqual({ kind: "json", json });
  await waitFor(() => expect(screen.getByRole("textbox", { name: "Server JSON" })).toHaveValue(""));
  await waitFor(() => expect(toastMessages(panel.toast)).toContain("Cancelled"));
  expectNoFragment("fake-token-1234");

  fireEvent.click(screen.getByRole("button", { name: "Use the form" }));
  expect(screen.queryByRole("textbox", { name: "Server JSON" })).toBeNull();
  fireEvent.click(screen.getByRole("radio", { name: "Local program" }));
  expect(screen.getByRole("textbox", { name: "Program" })).toBeInTheDocument();
});
