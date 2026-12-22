import { expect, test } from "vitest";
import { createLineDecoder, encode } from "../src/protocol.js";

test("encode_appends_newline", () => {
  const line = encode({ jsonrpc: "2.0", id: 1, result: {} });
  expect(line.endsWith("\n")).toBe(true);
  expect(line.indexOf("\n")).toBe(line.length - 1);
  expect(JSON.parse(line)).toEqual({ jsonrpc: "2.0", id: 1, result: {} });
});

test("decoder_joins_split_chunks", () => {
  const messages: unknown[] = [];
  const errors: string[] = [];
  const feed = createLineDecoder(
    (m) => messages.push(m),
    (l) => errors.push(l),
  );
  const full = encode({ jsonrpc: "2.0", id: 7, method: "initialize", params: {} });
  const cut = Math.floor(full.length / 2);
  feed(full.slice(0, cut));
  expect(messages).toEqual([]);
  feed(full.slice(cut));
  expect(messages).toEqual([{ jsonrpc: "2.0", id: 7, method: "initialize", params: {} }]);
  expect(errors).toEqual([]);
  feed(`${encode({ a: 1 })}${encode({ b: 2 })}`);
  expect(messages.slice(1)).toEqual([{ a: 1 }, { b: 2 }]);
});

test("decoder_reports_bad_line_and_continues", () => {
  const messages: unknown[] = [];
  const errors: string[] = [];
  const feed = createLineDecoder(
    (m) => messages.push(m),
    (l) => errors.push(l),
  );
  feed(`${encode({ first: true })}this is not json\n${encode({ second: true })}`);
  expect(errors).toEqual(["this is not json"]);
  expect(messages).toEqual([{ first: true }, { second: true }]);
});
