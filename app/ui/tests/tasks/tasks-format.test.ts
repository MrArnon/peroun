import { expect, test } from "vitest";
import { tokens } from "../../src/chat/tasks/format";

test("tokens_round_without_a_trailing_zero", () => {
  expect(tokens(999)).toBe("999 tokens");
  expect(tokens(1000)).toBe("1k tokens");
  expect(tokens(12_345)).toBe("12.3k tokens");
  expect(tokens(999_949)).toBe("999.9k tokens");
});

test("tokens_move_to_millions_before_1000k", () => {
  expect(tokens(999_950)).toBe("1M tokens");
  expect(tokens(2_500_000)).toBe("2.5M tokens");
});
