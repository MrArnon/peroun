import { vi } from "vitest";

const tauri = vi.hoisted(() => ({ setTheme: vi.fn() }));

export { tauri };

// A test that mocks the window calls itself keeps its own mock.
const own = await import("../../src/ui/windowCalls");
if (!vi.isMockFunction(own.windowIsFocused)) {
  vi.doMock("../../src/ui/windowCalls", () => ({
    windowSetTheme: tauri.setTheme,
    windowIsFocused: () => Promise.resolve(false),
    windowSetBadge: () => Promise.resolve(),
  }));
}

type Listener = (e: { matches: boolean }) => void;

export interface FakeOs {
  matches: boolean;
  fire(matches: boolean): void;
  listenerCount(): number;
}

export function installMatchMedia(initialDark: boolean): FakeOs {
  const listeners = new Set<Listener>();
  const os: FakeOs = {
    matches: initialDark,
    fire(matches) {
      os.matches = matches;
      for (const fn of [...listeners]) fn({ matches });
    },
    listenerCount: () => listeners.size,
  };
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    writable: true,
    value: (query: string) => ({
      get matches() {
        return query.includes("dark") ? os.matches : !os.matches;
      },
      media: query,
      addEventListener: (_t: string, fn: Listener) => listeners.add(fn),
      removeEventListener: (_t: string, fn: Listener) => listeners.delete(fn),
      addListener: (fn: Listener) => listeners.add(fn),
      removeListener: (fn: Listener) => listeners.delete(fn),
    }),
  });
  return os;
}

export function resetEnvironment(): void {
  vi.resetModules();
  localStorage.clear();
  delete document.documentElement.dataset.theme;
  document.documentElement.style.colorScheme = "";
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
}
