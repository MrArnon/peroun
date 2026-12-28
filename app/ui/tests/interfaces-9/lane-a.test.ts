import { expect, test } from "vitest";
import { lastModels, rememberModels } from "../../src/chat/modelCache";
import { slashMatches } from "../../src/chat/slashMatch";

type Command = { name: string; description: string };

const command = (name: string): Command => ({ name, description: `Fake ${name}` });

test("slash_match_stub_is_the_prefix_filter", () => {
  const commands = ["review", "reset", "fake-review", "tidy"].map(command);
  expect(slashMatches(commands, "re")).toEqual({ shown: [commands[0], commands[1]], more: 0 });
  expect(slashMatches(commands, "tid")).toEqual({ shown: [commands[3]], more: 0 });
  expect(slashMatches(commands, "zzz")).toEqual({ shown: [], more: 0 });

  const many = Array.from({ length: 60 }, (_, i) => command(`fake-${i}`));
  const all = slashMatches(many, "fake");
  expect(all.shown, "the stub shows every match").toHaveLength(60);
  expect(all.more).toBe(0);
});

test("model_cache_stub_keeps_nothing", () => {
  const rows = [{ value: "fake-model", displayName: "Fake model", description: "" }];
  expect(lastModels("default:inherit")).toBeNull();
  rememberModels("default:inherit", rows as never);
  expect(lastModels("default:inherit")).toBeNull();
  rememberModels("fake-agent:fake-profile", rows as never);
  expect(lastModels("fake-agent:fake-profile")).toBeNull();
});
