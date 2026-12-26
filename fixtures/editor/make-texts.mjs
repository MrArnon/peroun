// Writes the encoding and line-end fixtures into text/ beside this script.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const out = join(dirname(fileURLToPath(import.meta.url)), "text");
mkdirSync(out, { recursive: true });

const lines = [
  "fake-sample alpha",
  "beta = 2 \u00d7 gamma",
  "\u03b4\u03ad\u03bb\u03c4\u03b1 \ud83d\ude00 end",
];
const ends = {
  lf: `${lines.join("\n")}\n`,
  crlf: `${lines.join("\r\n")}\r\n`,
  mixed: `${lines[0]}\r\n${lines[1]}\n${lines[2]}\r\n`,
  cr: `${lines.join("\r")}\r`,
  "no-final": lines.join("\n"),
};

const utf16be = (s) => {
  const le = Buffer.from(s, "utf16le");
  for (let i = 0; i < le.length; i += 2) [le[i], le[i + 1]] = [le[i + 1], le[i]];
  return le;
};
const encodings = {
  utf8: (s) => Buffer.from(s, "utf8"),
  "utf8-bom": (s) => Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from(s, "utf8")]),
  utf16le: (s) => Buffer.concat([Buffer.from([0xff, 0xfe]), Buffer.from(s, "utf16le")]),
  utf16be: (s) => Buffer.concat([Buffer.from([0xfe, 0xff]), utf16be(s)]),
};

for (const [enc, encode] of Object.entries(encodings)) {
  for (const [end, text] of Object.entries(ends))
    writeFileSync(join(out, `${enc}-${end}.txt`), encode(text));
}
writeFileSync(join(out, "marks.txt"), "safe\u202e txet desrever\nzero\u200bwidth\n");
writeFileSync(
  join(out, "invalid-utf8.txt"),
  Buffer.concat([
    Buffer.from("fake-sample before\n"),
    Buffer.from([0xc3, 0x28, 0xff, 0xfe, 0x80]),
    Buffer.from("\nafter\n"),
  ]),
);
