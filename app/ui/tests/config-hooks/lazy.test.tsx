import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { HookRequest } from "../../src/config/types";
import { overview } from "./helpers";

const state = vi.hoisted(() => {
  let open: () => void = () => {};
  const wait = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { wait, open: () => open(), editor: 0, api: 0 };
});

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("../../src/config/configApi", async () => {
  state.api++;
  return (await import("./helpers")).configApiMock();
});
vi.mock("../../src/config/HookEditor", async () => {
  state.editor++;
  await state.wait;
  const HookEditor = ({ request }: { request: HookRequest }) => (
    <p>Fake hook editor for {request.kind}</p>
  );
  return { HookEditor, default: HookEditor };
});

afterEach(cleanup);

test("hook_editor_is_lazy", async () => {
  const { HookEditorSlot } = await import("../../src/config/HookEditorSlot");
  expect(state.editor).toBe(0);
  expect(state.api).toBe(0);
  render(
    <HookEditorSlot
      request={{ kind: "remove", hookId: "cfg-1/0123456789abcdef" }}
      overview={overview()}
      onDone={() => {}}
    />,
  );
  expect(await screen.findByText("Loading…")).toBeInTheDocument();
  expect(state.editor).toBe(1);
  await act(async () => state.open());
  expect(await screen.findByText("Fake hook editor for remove")).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).toBeNull();
  expect(state.editor).toBe(1);
});
