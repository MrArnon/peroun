import { beforeEach, expect, test, vi } from "vitest";

const sent = vi.hoisted(() => [] as unknown[]);
vi.mock("@tauri-apps/api/event", () => ({
  emit: async (_event: string, payload: unknown) => {
    sent.push(payload);
  },
}));

import { makeRelease11Command, type Release11Fake } from "../../src/demo/fakeRelease11";
import { BRANCHES, repoState } from "../../src/demo/release11Data";

const fresh = (): Release11Fake => ({
  repo: repoState(),
  branches: { ...BRANCHES, branches: BRANCHES.branches.map((b) => ({ ...b })) },
});
const current = (fake: Release11Fake) =>
  fake.branches?.branches.filter((b) => b.current).map((b) => b.name);

beforeEach(() => {
  sent.length = 0;
});

test("switching to a local branch keeps its whole name", () => {
  const fake = fresh();
  makeRelease11Command(fake)("git_switch", { name: "demo/totals" });
  expect(fake.repo?.branch).toBe("demo/totals");
  expect(current(fake)).toEqual(["demo/totals"]);
});

test("switching to a remote branch makes a local one of its own name", () => {
  const fake = fresh();
  makeRelease11Command(fake)("git_switch", { name: "origin/demo/import" });
  expect(fake.repo?.branch).toBe("demo/import");
  expect(current(fake)).toEqual(["demo/import"]);
  expect(fake.branches?.branches.find((b) => b.name === "demo/import")?.remote).toBe(false);
  expect(fake.branches?.branches.some((b) => b.name === "origin/demo/import")).toBe(true);
});

test("a created branch keeps its name and is listed as current", () => {
  const fake = fresh();
  makeRelease11Command(fake)("git_create_branch", { name: "feature/x" });
  expect(fake.repo?.branch).toBe("feature/x");
  expect(current(fake)).toEqual(["feature/x"]);
});

test("the shell echoes a dropped name that is not plain ASCII", async () => {
  const fake: Release11Fake = { shell: { id: "pty-demo", text: "", echo: true } };
  const name = "'/work/demo/café notes.md'";
  const data = btoa(String.fromCharCode(...new TextEncoder().encode(name)));
  makeRelease11Command(fake)("pty_write", { id: "pty-demo", dataBase64: data });
  await Promise.resolve();
  const echoed = (sent[0] as { dataBase64: string }).dataBase64;
  const bytes = Uint8Array.from(atob(echoed), (c) => c.charCodeAt(0));
  expect(new TextDecoder().decode(bytes)).toBe(name);
});
