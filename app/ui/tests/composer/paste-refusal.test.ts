import { afterEach, expect, test, vi } from "vitest";
import type { Attachment } from "../../src/agent-types";
import * as api from "../../src/api";
import { paste } from "../../src/chat/attachments/actions";
import { clearPendingAttachments, pendingAttachments } from "../../src/chat/attachments/pending";

vi.mock("../../src/api");

const image = (name: string): Attachment => ({
  id: `att-${name}`,
  kind: "image",
  name,
  path: null,
  mediaType: "image/png",
  bytes: 4,
  width: 1,
  height: 1,
  previewDataUrl: null,
});

afterEach(() => clearPendingAttachments("s-paste"));

test("a_refusal_is_kept_when_another_paste_succeeds_later", async () => {
  vi.mocked(api.attachmentAddImage).mockImplementation((_key, _type, _data, name) =>
    name === "fake.svg"
      ? Promise.reject(new Error("PNG, JPEG, GIF or WebP only."))
      : new Promise((resolve) => setTimeout(() => resolve(image(name ?? "x")), 20)),
  );
  const said: string[] = [];
  const files = [
    new File(["svg"], "fake.svg", { type: "image/svg+xml" }),
    new File(["png"], "fake.png", { type: "image/png" }),
  ];
  await paste("s-paste", files, (s) => said.push(s));

  expect(said.at(-1)).toBe("PNG, JPEG, GIF or WebP only.");
  expect(pendingAttachments("s-paste").map((a) => a.name)).toEqual(["fake.png"]);
});
