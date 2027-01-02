import { clearMocks } from "@tauri-apps/api/mocks";
import { act, waitFor } from "@testing-library/react";
import ReactDOM, { type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

const KEY = "peroun.settingsFolded";
const roots: Root[] = [];

// The app goes on loading its lazy parts after the check; they land before it unmounts.
async function settled() {
  await waitFor(
    () => {
      expect(document.documentElement.dataset.demoStep).toBeDefined();
      expect(document.body.textContent).not.toMatch(/Loading/);
    },
    { timeout: 15_000 },
  );
  await new Promise<void>((done) => {
    let quiet = setTimeout(end, 300);
    const cap = setTimeout(end, 10_000);
    const seen = new MutationObserver(() => {
      clearTimeout(quiet);
      quiet = setTimeout(end, 300);
    });
    seen.observe(document.body, { subtree: true, childList: true, characterData: true });
    function end() {
      seen.disconnect();
      clearTimeout(quiet);
      clearTimeout(cap);
      done();
    }
  });
}

type Scene = { storage: Record<string, string> };

const scenes = async () => {
  const mod = (await import("../../src/demo/scenes")) as unknown as {
    DEMO_STATES: { id: string }[];
    sceneFor: (state: string, now: number) => Scene;
  };
  const now = Date.now();
  const storageOf = (id: string) => {
    try {
      return mod.sceneFor(id, now).storage ?? null;
    } catch {
      return null;
    }
  };
  const all = mod.DEMO_STATES.flatMap((s) => {
    const storage = storageOf(s.id);
    return storage ? [{ id: s.id, storage }] : [];
  });
  return {
    without: all.find((s) => !(KEY in s.storage)),
    with: all.find((s) => KEY in s.storage),
  };
};

const boot = async (id: string) => {
  const root = document.createElement("div");
  root.id = "root";
  document.body.append(root);
  window.history.replaceState(null, "", `/demo.html?state=${encodeURIComponent(id)}`);
  localStorage.setItem(KEY, JSON.stringify(["chat", "agents"]));
  vi.resetModules();
  delete document.documentElement.dataset.demoStep;
  await act(async () => {
    await import("../../src/demo/main");
  });
};

beforeEach(() => {
  localStorage.clear();
  installMatchMedia(false);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  stubLayout();
  stubObservers();
  Element.prototype.scrollIntoView = vi.fn();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  const create = ReactDOM.createRoot;
  vi.spyOn(ReactDOM, "createRoot").mockImplementation((...a) => {
    const root = create(...a);
    roots.push(root);
    return root;
  });
});

afterEach(async () => {
  await settled();
  await act(async () => {
    for (const root of roots.splice(0)) root.unmount();
    await new Promise((r) => setTimeout(r, 50));
  });
  document.getElementById("root")?.remove();
  await new Promise((r) => setTimeout(r, 0));
  clearMocks();
  vi.restoreAllMocks();
  localStorage.clear();
  window.history.replaceState(null, "", "/");
});

test("the_demo_seeds_open_settings", async () => {
  const { without } = await scenes();
  expect(without, "a scene that does not set the folds").toBeDefined();
  await boot(without?.id as string);
  await waitFor(() => expect(localStorage.getItem(KEY)).toBe("[]"), { timeout: 5000 });
});

test("the_demo_seeds_open_settings: a scene's own folds are kept", async () => {
  const { with: own } = await scenes();
  expect(own, "a scene that sets the folds").toBeDefined();
  await boot(own?.id as string);
  await waitFor(() => expect(localStorage.getItem(KEY)).toBe(own?.storage[KEY]), {
    timeout: 5000,
  });
});
