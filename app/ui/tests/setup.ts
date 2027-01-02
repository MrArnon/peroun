import "@testing-library/jest-dom/vitest";
import { cleanup, configure } from "@testing-library/react";
import { afterAll, beforeEach, vi } from "vitest";

// Hosted CI runners under coverage can take well over a second per async step.
configure({ asyncUtilTimeout: 5000 });

// A tree left mounted at a file's end would render again once its page is torn down.
afterAll(async () => {
  cleanup();
  vi.useRealTimers();
  await new Promise((r) => setTimeout(r, 20));
});

const COLLAPSE_DEFAULT_KEY = "peroun.collapseGroupsByDefault";
const SETTINGS_FOLDED_KEY = "peroun.settingsFolded";

// Suites written for open repository groups and open Settings categories keep them open; they
// clear storage in their own beforeEach, which runs after this one, so clearing keeps both.
if (typeof window !== "undefined" && typeof Storage !== "undefined") {
  const clear = Storage.prototype.clear;
  const setItem = Storage.prototype.setItem;
  const openGroups = (storage: Storage) => {
    try {
      setItem.call(storage, COLLAPSE_DEFAULT_KEY, "false");
      setItem.call(storage, SETTINGS_FOLDED_KEY, "[]");
    } catch {
      // A suite that makes storage throw tests that path on purpose.
    }
  };
  Storage.prototype.clear = function (this: Storage) {
    clear.call(this);
    if (this === window.localStorage) openGroups(this);
  };
  beforeEach(() => openGroups(window.localStorage));
}
