import { vi } from "vitest";

// Each test file passes these to vi.mock, which must stay in the file itself.
export async function viewerApiMock(importOriginal: () => Promise<unknown>) {
  const real = (await importOriginal()) as Record<string, unknown>;
  return {
    ...real,
    viewerText: vi.fn(),
    viewerOpenRelative: vi.fn(),
    viewerBytes: vi.fn(),
    viewerStat: vi.fn(() => Promise.resolve(null)),
  };
}

export async function apiMock(importOriginal: () => Promise<unknown>) {
  const real = (await importOriginal()) as Record<string, unknown>;
  return {
    ...real,
    viewerClose: vi.fn(() => Promise.resolve()),
    resolvePath: vi.fn(() => Promise.resolve(null)),
    openPath: vi.fn(),
    revealPath: vi.fn(),
  };
}

export async function codeBlockMock() {
  const { createElement } = await import("react");
  return {
    CodeBlock: (p: { text: string; language: string | null }) =>
      createElement(
        "pre",
        { "data-testid": "code-block", "data-language": p.language ?? "" },
        p.text,
      ),
  };
}

export async function languagesMock(importOriginal: () => Promise<unknown>) {
  const real = (await importOriginal()) as Record<string, unknown>;
  const known: Record<string, string> = { ts: "typescript", yaml: "yaml" };
  return {
    ...real,
    languageFor: vi.fn((hint: string | null) => (hint ? (known[hint] ?? null) : null)),
  };
}

export const codeViewSpy = vi.fn();

export async function codeViewMock() {
  const { createElement } = await import("react");
  return {
    default: (p: { file: { id: string } }) => {
      codeViewSpy(p);
      return createElement("div", { "data-testid": "code-view" }, `code view ${p.file.id}`);
    },
  };
}
