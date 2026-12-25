import { expect, test, vi } from "vitest";

const chunk = vi.hoisted(() => ({ fail: true }));

vi.mock("../../src/api");
vi.mock("../../src/chat/attachments/attaching", () => {
  if (chunk.fail) throw new Error("fake chunk failure");
  return { fake: "attaching" };
});

test("a_failed_load_of_the_attaching_code_is_tried_again", async () => {
  const load = await import("../../src/chat/attachments/load");
  await expect(load.loadAttaching()).rejects.toThrow();
  expect(load.attaching).toBeUndefined();

  chunk.fail = false;
  await expect(load.loadAttaching()).resolves.toMatchObject({ fake: "attaching" });
  expect(load.attaching).toMatchObject({ fake: "attaching" });
});
