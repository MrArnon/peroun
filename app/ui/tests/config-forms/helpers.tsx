import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { expect, vi } from "vitest";
import type {
  ConfigOverview,
  ConfigTarget,
  FormRequest,
  Preview,
  SettingsEdit,
} from "../../src/config/types";
import { preview } from "./fixtures";

export const api = {
  configOverview: vi.fn(),
  configStamps: vi.fn(),
  configPreview: vi.fn(),
  configSave: vi.fn(),
  configOpen: vi.fn(),
  configCheck: vi.fn(),
  configNew: vi.fn(),
  configDelete: vi.fn(),
  configBackups: vi.fn(),
  configRestore: vi.fn(),
  configForgetBackups: vi.fn(),
  configPickFolder: vi.fn(),
  configHookEdit: vi.fn(),
  configHookRemove: vi.fn(),
  configHookSetOn: vi.fn(),
  configHookSample: vi.fn(),
  configHookRun: vi.fn(),
  configPluginItems: vi.fn(),
};

export const configApiMock = () => api;

export function resetApi() {
  for (const fn of Object.values(api)) fn.mockReset();
  api.configStamps.mockResolvedValue("fake-stamp");
  api.configPreview.mockResolvedValue(preview());
  api.configNew.mockResolvedValue(preview({ previewId: "fake-preview-new" }));
  api.configDelete.mockResolvedValue(preview({ previewId: "fake-preview-delete" }));
  api.configRestore.mockResolvedValue(preview({ previewId: "fake-preview-restore" }));
  api.configSave.mockResolvedValue({ kind: "saved", itemId: "cfg-settings-user" });
  api.configOpen.mockResolvedValue("/fake/opened/path.md");
  api.configBackups.mockResolvedValue([]);
  api.configForgetBackups.mockResolvedValue(undefined);
  api.configPickFolder.mockResolvedValue(null);
  api.configPluginItems.mockResolvedValue({ items: [], hooks: [], status: null });
}

export function fresh() {
  cleanup();
  resetApi();
}

type FormsProps = { form: FormRequest; overview: ConfigOverview; onDone(saved: boolean): void };
type DiffProps = {
  preview: Preview;
  busy: boolean;
  outcome: string | null;
  onSave(): void;
  onCancel(): void;
};

async function slot<P>(path: "ConfigFormsSlot" | "ConfigDiffSlot"): Promise<ComponentType<P>> {
  const mod = (path === "ConfigFormsSlot"
    ? await import("../../src/config/ConfigFormsSlot")
    : await import("../../src/config/ConfigDiffSlot")) as unknown as Record<string, unknown>;
  return (mod[path] ?? mod.default) as ComponentType<P>;
}

export async function renderForm(form: FormRequest, overview: ConfigOverview) {
  const Slot = await slot<FormsProps>("ConfigFormsSlot");
  const onDone = vi.fn();
  render(<Slot form={form} overview={overview} onDone={onDone} />);
  return onDone;
}

export async function renderDiff(props: Partial<DiffProps> & { preview: Preview }) {
  const Slot = await slot<DiffProps>("ConfigDiffSlot");
  const all: DiffProps = {
    busy: false,
    outcome: null,
    onSave: vi.fn(),
    onCancel: vi.fn(),
    ...props,
  };
  const view = render(<Slot {...all} />);
  return {
    ...all,
    rerender: (next: Partial<DiffProps>) => view.rerender(<Slot {...all} {...next} />),
  };
}

export const reviewButton = () => screen.getByRole("button", { name: /^Review$/ });
export const findReview = () => screen.findByRole("button", { name: /^Review$/ });
export const findReviewDialog = () => screen.findByRole("dialog", { name: /^Review changes to/ });
export const queryReviewDialog = () => screen.queryByRole("dialog", { name: /^Review changes to/ });

export function section(name: RegExp, scope: HTMLElement = document.body): HTMLElement {
  for (const role of ["region", "group", "list"] as const) {
    const found = within(scope).queryAllByRole(role, { name });
    if (found.length > 0) return found[0];
  }
  throw new Error(`no section named ${name}`);
}

export function rows(scope: HTMLElement): HTMLElement[] {
  const items = within(scope).queryAllByRole("listitem");
  return items.length > 0 ? items : within(scope).queryAllByRole("row");
}

type Field = HTMLInputElement | HTMLTextAreaElement;

export function fields(scope: HTMLElement = document.body): Field[] {
  return [
    ...scope.querySelectorAll<Field>(
      'input:not([type="radio"]):not([type="checkbox"]):not([type="hidden"]), textarea',
    ),
  ];
}

export const emptyFields = (scope: HTMLElement = document.body) =>
  fields(scope).filter((f) => f.value === "");

export function rowWith(text: string, scope: HTMLElement = document.body): HTMLElement {
  const all = [...within(scope).queryAllByRole("listitem"), ...within(scope).queryAllByRole("row")];
  const matches = all.filter(
    (r) => (r.textContent ?? "").includes(text) || fields(r).some((f) => f.value === text),
  );
  if (matches.length === 0) throw new Error(`no row with ${text}`);
  return matches.reduce((a, b) =>
    (a.textContent ?? "").length <= (b.textContent ?? "").length ? a : b,
  );
}

export function typeInto(field: Element, value: string) {
  fireEvent.change(field, { target: { value } });
}

export function typeAndCommit(field: Element, value: string) {
  typeInto(field, value);
  fireEvent.keyDown(field, { key: "Enter", code: "Enter" });
}

export function noFieldHolds(text: string) {
  for (const f of fields()) expect(f.value).not.toContain(text);
}

export async function reviewCall(
  times = 1,
): Promise<[ConfigTarget, SettingsEdit[], string | null]> {
  const review = reviewButton();
  await waitFor(() => expect(review).toBeEnabled());
  fireEvent.click(review);
  await waitFor(() => expect(api.configPreview).toHaveBeenCalledTimes(times));
  return api.configPreview.mock.calls[times - 1] as [ConfigTarget, SettingsEdit[], string | null];
}

export async function reviewEdits(): Promise<SettingsEdit[]> {
  return (await reviewCall())[1];
}

export async function expectReviewBlocked() {
  await waitFor(() => expect(reviewButton()).toBeDisabled());
  fireEvent.click(reviewButton());
  await Promise.resolve();
  expect(api.configPreview).not.toHaveBeenCalled();
}

type ViewProps = {
  folders: { path: string; label: string }[];
  visible: boolean;
  openEditor(path: string): void;
};

export async function renderView() {
  const mod = (await import("../../src/config/ConfigViewSlot")) as unknown as Record<
    string,
    unknown
  >;
  const Slot = (mod.ConfigViewSlot ?? mod.default) as ComponentType<ViewProps>;
  const openEditor = vi.fn();
  render(<Slot folders={[]} visible={true} openEditor={openEditor} />);
  await waitFor(() => expect(api.configOverview).toHaveBeenCalledWith(null));
  return openEditor;
}

export function groupOf(heading: HTMLElement, button: RegExp): HTMLElement {
  let node: HTMLElement | null = heading.parentElement;
  while (node) {
    if (within(node).queryAllByRole("button", { name: button }).length === 1) return node;
    node = node.parentElement;
  }
  throw new Error(`no group around ${heading.textContent} with one ${button} button`);
}
