import "@testing-library/jest-dom/vitest";
import { beforeEach } from "vitest";

const COLLAPSE_DEFAULT_KEY = "peroun.collapseGroupsByDefault";

// Suites written for open repository groups keep them open; they clear storage in their own
// beforeEach, which runs after this one, so clearing keeps the setting too.
if (typeof window !== "undefined" && typeof Storage !== "undefined") {
  const clear = Storage.prototype.clear;
  const setItem = Storage.prototype.setItem;
  const openGroups = (storage: Storage) => {
    try {
      setItem.call(storage, COLLAPSE_DEFAULT_KEY, "false");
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
