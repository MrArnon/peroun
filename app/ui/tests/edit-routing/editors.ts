import { act } from "@testing-library/react";
import { type Mock, vi } from "vitest";
import {
  dirtyPaths,
  drop,
  type EditorHandle,
  registerEditor,
  setDirty,
} from "../../src/editor/dirty";

export type FakeHandle = EditorHandle & {
  save: Mock<() => Promise<boolean>>;
  discard: Mock<() => void>;
};

const registered = new Set<string>();

export const fakeEditor = (
  path: string,
  { saves = true, blocked = null }: { saves?: boolean; blocked?: string | null } = {},
): FakeHandle => {
  const handle = {
    save: vi.fn<() => Promise<boolean>>(() => Promise.resolve(saves)),
    discard: vi.fn<() => void>(),
    blocked: () => blocked,
  };
  registered.add(path);
  act(() => {
    registerEditor(path, handle);
  });
  return handle;
};

export const dirtyEditor = (
  path: string,
  options?: { saves?: boolean; blocked?: string | null },
) => {
  const handle = fakeEditor(path, options);
  act(() => setDirty(path, true));
  return handle;
};

export const forgetEditors = () => {
  act(() => {
    for (const path of [...registered, ...dirtyPaths()]) drop(path);
  });
  registered.clear();
};
