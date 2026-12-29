import { vi } from "vitest";
import { mocks } from "../workspace/helpers";

export const DOTS = "2026-01-01T0700..2026-01-02T0700.record.md";
export const REPORT = `/r/reports/${DOTS}`;
export const WEEKLY = "/k/notes/weekly.md";
export const SPACED = "/k/notes/a b.md";
export const HOME_TODAY = "/home/fake-user/work/today.md";
export const BETA = "/r/src/beta.ts";
export const OUTSIDE = "/elsewhere/fake-report.md";

const SUFFIX = /(?::\d+(?::\d+)?|#L\d+(?:C\d+)?(?:-L\d+(?:C\d+)?)?)$/;

// What the fake core answers for each target the page may ask about, as given.
const ANSWERS: Record<string, string> = {
  [REPORT]: REPORT,
  [`reports/${DOTS}`]: REPORT,
  [WEEKLY]: WEEKLY,
  [SPACED]: SPACED,
  "~/work/today.md": HOME_TODAY,
  "reports/summary.md": "/r/reports/summary.md",
  "reports/a b.md": "/r/reports/a b.md",
  "reports/a%20b.md": "/r/reports/a%20b.md",
  "/r/notes.v2.final.md": "/r/notes.v2.final.md",
  [BETA]: BETA,
  "src/beta.ts": BETA,
  "/r/tools/run.sh": "/r/tools/run.sh",
  "/r/Fake.app": "/r/Fake.app",
  "/r/tools/setup.ps1": "/r/tools/setup.ps1",
  "/r/tools/start.lnk": "/r/tools/start.lnk",
};

export const fakeResolve = (_cwd: string, raw: string): string | null =>
  ANSWERS[raw.replace(SUFFIX, "")] ?? null;

export const useFakeCore = () => {
  mocks.resolvePath = vi.fn((cwd: string, path: string) => Promise.resolve(fakeResolve(cwd, path)));
};

export const askedPaths = (): string[] =>
  (mocks.resolvePath?.mock.calls ?? []).map((c) => String(c[1]));

export const tooltipOf = (el: HTMLElement): string =>
  el.getAttribute("title") ||
  el.closest("[title]")?.getAttribute("title") ||
  el.querySelector("[title]")?.getAttribute("title") ||
  "";
