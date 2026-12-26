# Editor fixtures

Synthetic files for Plan 5's tests, made by the scripts below (their source is copied here and
lives beside this file). Nothing here comes from a real project or session. Every lane reads
these files and never edits them; `lsp/` belongs to the language tasks' test authors.

| Path | What it is | Made by |
| --- | --- | --- |
| `text/<encoding>-<ends>.txt` | three short lines (one non-ASCII, one with a character outside the Basic Multilingual Plane) in each encoding (`utf8`, `utf8-bom`, `utf16le` and `utf16be`, both UTF-16 with a byte order mark) and each line end (`lf`, `crlf`, `mixed` CRLF and LF, `cr` bare CR, `no-final` LF without a final line end); 20 files | `make-texts.mjs` |
| `text/marks.txt` | a right-to-left override (U+202E) and a zero-width space (U+200B) | `make-texts.mjs` |
| `text/invalid-utf8.txt` | UTF-8 with invalid bytes (`C3 28 FF FE 80`) in the middle | `make-texts.mjs` |
| `text/.gitattributes` | keeps the bytes above as they are (`-text`) | by hand |
| `make-hostile-repo.sh <dir>` | builds a repository whose configuration runs a marker script from `core.fsmonitor`, `diff.external`, a textconv driver, `core.pager` and a clean filter, with one changed and one untracked file; a marker appends to `<dir>/../markers.log`, so a safe reader leaves no such file | itself |
| `make-large-repo.sh <dir> [count]` | builds a repository of 100,000 small committed files in 100 folders (every 50th holds `fake-needle`), then one unstaged change, one staged change, an untracked file and ignored paths; made in `/tmp`, never committed | itself |
| `fake-lsp.mjs <scenario.json>` | the scripted language server (below) | by hand |
| `fake-lsp/<behaviour>.json` | one scenario per behaviour of the fake server | by hand |

Run `node fixtures/editor/make-texts.mjs` to write `text/` again; the output is byte-for-byte the
committed files.

## The fake language server

`node fake-lsp.mjs <scenario.json>` speaks the protocol on standard input and output, with no
dependencies. Every scenario key is optional:

| Key | Effect |
| --- | --- |
| `capabilities` | the `capabilities` it answers to `initialize` (default: open and close, incremental change sync, save, hover, definition, completion with trigger `.` and resolve) |
| `replies` | method name → the `result` it answers; without one, `initialize` answers the capabilities, completion answers an empty list and every other request `null` |
| `delayMs` | method name → milliseconds before it answers |
| `onOpen` | messages it sends after each `textDocument/didOpen`; the string `"$uri"` anywhere in them becomes the opened document's URI; an item with `"request": true` is sent as a request with the id `fake-<n>` |
| `requests` | requests it sends after `initialized` (ids `fake-<n>`); their answers are logged |
| `raw` | strings it writes as they are after `initialized`, one every 10 ms so each arrives as its own read; each character U+0000 to U+00FF is one byte |
| `stderr` | a number of bytes it writes to standard error at start |
| `child` | `true`: it starts a child process that sleeps 600 s and logs `{"child": <pid>}` |
| `exitOn` | a method after which it exits with code 3 |
| `ignoreShutdown` | `true`: it never answers `shutdown`, ignores `exit` and stays when its input closes |
| `noRead` | `true`: after `initialized` it stops reading its input, so the client's writes back up |
| `log` | a path where it appends `{"received": <message>}` for every message it receives (answers to its own requests included) and the child line |

After `shutdown` it exits with 0 on `exit`, with 1 on an `exit` without `shutdown`, and with 4 on
a message without a `Content-Length` header. It exits with 0 when its input closes.

The scenarios:

| File | Shows |
| --- | --- |
| `default.json` | the defaults |
| `capabilities.json` | full sync, no hover |
| `replies.json` | hover (Markdown with markup in it), definition, two completion items, resolve |
| `delay.json` | hover answered after 300 ms, completion after 50 ms |
| `on-open.json` | diagnostics, progress, a log message and a `workspace/applyEdit` request after each open |
| `requests.json` | `workspace/configuration`, `client/registerCapability`, `window/workDoneProgress/create` and an unknown method |
| `raw-oversized.json` | `Content-Length: 99999999999` |
| `raw-missing-length.json` | a header block without `Content-Length` |
| `raw-repeated-length.json` | `Content-Length` twice |
| `raw-non-ascii-header.json` | a header with the byte `E9` |
| `raw-long-headers.json` | 8,193 B of headers |
| `raw-split.json` | one message in four reads, split inside the header name and the line end |
| `stderr.json` | 1 MiB of error output at start |
| `child.json` | a sleeping child process |
| `exit-on.json` | exits with 3 after the first hover |
| `ignore-shutdown.json` | never stops by itself |
| `no-read.json` | stops reading after `initialized` |

Each scenario was run once against a small client (P5-S1, `docs/spikes/s7-editor-probe.md`).

## `make-texts.mjs`

```js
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
```

## `make-hostile-repo.sh`

```sh
#!/bin/sh
# Usage: make-hostile-repo.sh <new-dir>
# A repository whose configuration runs a marker script from every hook git offers to a reader:
# core.fsmonitor, diff.external, a textconv driver, core.pager and a clean filter. Each marker
# appends its name to <new-dir>/../markers.log, so a safe reader leaves that file absent.
set -eu
repo=$1
mkdir -p "$repo"
repo=$(cd "$repo" && pwd)
log="$(dirname "$repo")/markers.log"
marker() {
  printf '#!/bin/sh\necho %s >> "%s"\ncat\n' "$1" "$log" > "$repo/../marker-$1.sh"
  chmod +x "$repo/../marker-$1.sh"
}
for m in fsmonitor external textconv pager clean; do marker "$m"; done
git -C "$repo" init -q -b main
git -C "$repo" config user.name fake-author
git -C "$repo" config user.email fake-author@example.invalid
printf 'fake-sample alpha\nbeta\n' > "$repo/beta.txt"
printf '*.txt diff=marker filter=marker\n' > "$repo/.gitattributes"
git -C "$repo" add beta.txt .gitattributes
git -C "$repo" commit -q -m "fake commit"
# Configured after the commit, so building the repository runs no marker.
git -C "$repo" config core.fsmonitor "$repo/../marker-fsmonitor.sh"
git -C "$repo" config diff.external "$repo/../marker-external.sh"
git -C "$repo" config diff.marker.textconv "$repo/../marker-textconv.sh"
git -C "$repo" config core.pager "$repo/../marker-pager.sh"
git -C "$repo" config filter.marker.clean "$repo/../marker-clean.sh"
printf 'fake-sample alpha\nbeta changed\n' > "$repo/beta.txt"
printf 'gamma\n' > "$repo/gamma.txt"
rm -f "$log"
```

## `make-large-repo.sh`

```sh
#!/bin/sh
# Usage: make-large-repo.sh <new-dir> [count]
# A repository of <count> (default 100000) small committed files in 100 folders. Every 50th file
# holds "fake-needle"; a few files are changed, staged, untracked and ignored afterwards. Made in
# /tmp by the checks that need it, never committed.
set -eu
repo=$1
count=${2:-100000}
mkdir -p "$repo"
git -C "$repo" init -q -b main
git -C "$repo" config user.name fake-author
git -C "$repo" config user.email fake-author@example.invalid
awk -v n="$count" -v root="$repo" 'BEGIN {
  for (d = 0; d < 100; d++) system("mkdir -p " root "/d" d)
  for (i = 0; i < n; i++) {
    f = root "/d" (i % 100) "/f" i ".txt"
    if (i % 50 == 0) print "line one\nfake-needle " i "\nline three" > f
    else print "line one\nfiller " i "\nline three" > f
    close(f)
  }
}'
printf 'ignored/\n*.log\n' > "$repo/.gitignore"
git -C "$repo" add -A
git -C "$repo" commit -q -m "fake commit"
printf 'changed\n' >> "$repo/d1/f1.txt"
printf 'staged\n' >> "$repo/d2/f2.txt"
git -C "$repo" add d2/f2.txt
mkdir -p "$repo/ignored" "$repo/new"
printf 'x\n' > "$repo/ignored/a.txt"
printf 'x\n' > "$repo/run.log"
printf 'fake-needle untracked\n' > "$repo/new/u.txt"
```
