import { expect, test } from "vitest";
import { decodeAuthMethods } from "../src/acp/decode-common.js";
import { MAX_AUTH_ARG_CHARS } from "../src/acp/limits.js";

const terminal = (id: string, env: Record<string, string>) => ({ id, type: "terminal", env });

test("terminal_method_variables_are_capped", () => {
  const longest = "a".repeat(MAX_AUTH_ARG_CHARS);
  const name = `F${"A".repeat(MAX_AUTH_ARG_CHARS - 1)}`;
  const decoded = decodeAuthMethods([
    terminal("fake-value-4096", { FAKE_LOGIN: longest }),
    terminal("fake-value-4097", { FAKE_LOGIN: `${longest}a` }),
    terminal("fake-name-4096", { [name]: "v" }),
    terminal("fake-name-4097", { [`${name}A`]: "v" }),
  ]);
  expect(decoded.map((m) => m.id)).toEqual(["fake-value-4096", "fake-name-4096"]);
  expect(decoded[0]?.env).toEqual({ FAKE_LOGIN: longest });
});
