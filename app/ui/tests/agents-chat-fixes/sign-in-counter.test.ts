import { expect, test } from "vitest";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";

const auth = {
  kind: "authRequired",
  methods: [{ id: "fake-method", name: "Fake method", description: null }],
} as never;

const signInN = (s: ChatState) => s.items.flatMap((i) => (i.kind === "signIn" ? [i.n] : []));

test("the_sign_in_number_comes_from_the_state", () => {
  const start = initialChatState();
  expect(signInN(reduce(start, auth))).toEqual(signInN(reduce(start, auth)));
  const once = reduce(start, auth);
  const twice = reduce(once, auth);
  expect(signInN(twice)).toHaveLength(1);
  expect(signInN(twice)[0]).not.toBe(signInN(once)[0]);
  const after = reduce(reduce(twice, { kind: "ready", slashCommands: [] } as never), auth);
  expect(signInN(after)[0]).not.toBe(signInN(twice)[0]);
});
