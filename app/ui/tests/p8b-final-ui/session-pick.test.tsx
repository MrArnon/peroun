import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { HOOK_ID, renderEditor, SAMPLE } from "../config-hooks/helpers";
import {
  api,
  runButton,
  SESSION_SAMPLE,
  SESSIONS,
  sampleField,
  sampleSelect,
} from "../config-samples/helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-samples/helpers")).configApiMock(),
);
vi.mock("../../src/config/ConfigDiffSlot", async () =>
  (await import("../config-hooks/helpers")).diffSlotMock(),
);

beforeEach(async () => (await import("../config-samples/helpers")).resetApi());
afterEach(cleanup);

async function openPanel() {
  await renderEditor({ kind: "run", hookId: HOOK_ID });
  const select = (await sampleSelect()) as HTMLSelectElement;
  const field = await sampleField();
  await waitFor(() => expect(field.value).toBe(SAMPLE));
  await waitFor(() => expect(select.options.length).toBe(SESSIONS.length + 1));
  return { select, field };
}

const deferred = <T,>() => {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((a, b) => {
    resolve = a;
    reject = b;
  });
  return { promise, resolve, reject };
};

test("a picked session shows while it is read", async () => {
  const read = deferred<{ sample: string; note: string | null }>();
  api.configSessionSample.mockReturnValue(read.promise);
  const { select, field } = await openPanel();
  fireEvent.change(select, { target: { value: SESSIONS[0].key } });
  await waitFor(() => expect(select.value).toBe(SESSIONS[0].key));
  expect(screen.getByText("Reading the session…")).toBeTruthy();
  expect(runButton()).toBeDisabled();
  read.resolve({ sample: SESSION_SAMPLE, note: null });
  await waitFor(() => expect(field.value).toBe(SESSION_SAMPLE));
  expect(select.value).toBe(SESSIONS[0].key);
  expect(screen.queryByText("Reading the session…")).toBeNull();
});

test("a session that cannot be read goes back to the source", async () => {
  const read = deferred<{ sample: string; note: string | null }>();
  api.configSessionSample.mockReturnValue(read.promise);
  const { select, field } = await openPanel();
  fireEvent.change(select, { target: { value: SESSIONS[1].key } });
  await waitFor(() => expect(select.value).toBe(SESSIONS[1].key));
  read.reject("fake: the session cannot be read");
  await waitFor(() => expect(select.value).toBe(""));
  expect(screen.queryByText("Reading the session…")).toBeNull();
  expect(field.value).toBe(SAMPLE);
  expect(screen.getByRole("alert").textContent).toContain("fake: the session cannot be read");
});
