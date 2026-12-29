import { expect, test, vi } from "vitest";

vi.mock("@xterm/xterm", async () => (await import("./scene")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("./scene")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("@tauri-apps/api/webview", async () => (await import("./scene")).webviewMock());

const { quotePath } = await import("../../src/terminalDrop");

const SAFE = "/fake/drop/alpha-1_b.c+d=e@f%g,h:i.ts";
const RECORD = "/fake/notes/2026-01-01T0700..2026-01-02T0700.record.md";
const SPACE = "/fake/drop/My Files/a b.txt";
const APOSTROPHE = "/fake/drop/it's.md";
const FISH_TRAP = String.raw`x\';rm -rf ~;#`;
const CURLY = "a\u2019; calc; \u2019b.txt";
const PERCENT = "%PATH%";
const BANG = "a!b";
const WINDOWS = String.raw`C:\My Files\a.txt`;
const DOUBLE = 'a"b';

type Row = [string, string | null];

const check = (quoting: Parameters<typeof quotePath>[1], rows: Row[]) => {
  for (const [path, want] of rows) {
    expect(quotePath(path, quoting), `${quoting}: ${path}`).toBe(want);
  }
};

test("quoting_per_shell", () => {
  check("posix", [
    [SAFE, SAFE],
    [RECORD, RECORD],
    [SPACE, `'${SPACE}'`],
    [APOSTROPHE, String.raw`'/fake/drop/it'\''s.md'`],
    [FISH_TRAP, String.raw`'x\'\'';rm -rf ~;#'`],
    [CURLY, `'${CURLY}'`],
    [PERCENT, PERCENT],
    [BANG, `'${BANG}'`],
    [WINDOWS, `'${WINDOWS}'`],
    [DOUBLE, `'${DOUBLE}'`],
    ["/fake/$HOME/`id`/*.md", "'/fake/$HOME/`id`/*.md'"],
  ]);

  check("fish", [
    [SPACE, `'${SPACE}'`],
    [APOSTROPHE, String.raw`'/fake/drop/it\'s.md'`],
    [FISH_TRAP, String.raw`'x\\\';rm -rf ~;#'`],
    [CURLY, `'${CURLY}'`],
    [BANG, `'${BANG}'`],
    [WINDOWS, String.raw`'C:\\My Files\\a.txt'`],
    [DOUBLE, `'${DOUBLE}'`],
  ]);
  // A safe path may stay bare or be quoted in fish; both type the same name.
  for (const path of [SAFE, RECORD, PERCENT]) {
    expect([path, `'${path}'`]).toContain(quotePath(path, "fish"));
  }

  check("powershell", [
    [SAFE, `'${SAFE}'`],
    [RECORD, `'${RECORD}'`],
    [SPACE, `'${SPACE}'`],
    [APOSTROPHE, "'/fake/drop/it''s.md'"],
    [FISH_TRAP, String.raw`'x\'';rm -rf ~;#'`],
    [CURLY, "'a\u2019\u2019; calc; \u2019\u2019b.txt'"],
    ["a\u2018b\u201ac\u201bd", "'a\u2018\u2018b\u201a\u201ac\u201b\u201bd'"],
    [PERCENT, `'${PERCENT}'`],
    [BANG, `'${BANG}'`],
    [WINDOWS, `'${WINDOWS}'`],
    [DOUBLE, `'${DOUBLE}'`],
    ["/fake/$env:HOME/a.txt", "'/fake/$env:HOME/a.txt'"],
  ]);

  check("cmd", [
    ["/fake/drop/alpha-1_b.c@g:h.ts", "/fake/drop/alpha-1_b.c@g:h.ts"],
    [RECORD, RECORD],
    [String.raw`C:\fake\alpha.ts`, String.raw`C:\fake\alpha.ts`],
    [SPACE, `"${SPACE}"`],
    [WINDOWS, `"${WINDOWS}"`],
    ["C:\\My Files\\", '"C:\\My Files\\\\"'],
    [APOSTROPHE, `"${APOSTROPHE}"`],
    [FISH_TRAP, `"${FISH_TRAP}"`],
    [CURLY, `"${CURLY}"`],
    [PERCENT, null],
    [BANG, null],
    [DOUBLE, null],
  ]);
  for (const c of "&()[]{}^=;'+,`~") {
    const path = String.raw`C:\fake\a${c}b.txt`;
    expect(quotePath(path, "cmd"), `cmd: ${path}`).toBe(`"${path}"`);
  }

  check("dquote", [
    [SAFE, `"${SAFE}"`],
    [RECORD, `"${RECORD}"`],
    [SPACE, `"${SPACE}"`],
    [WINDOWS, `"${WINDOWS}"`],
    [APOSTROPHE, `"${APOSTROPHE}"`],
    [CURLY, `"${CURLY}"`],
    [PERCENT, `"${PERCENT}"`],
    [BANG, `"${BANG}"`],
    [DOUBLE, null],
  ]);

  check("plain", [
    [SAFE, SAFE],
    [RECORD, RECORD],
    [PERCENT, PERCENT],
    [SPACE, null],
    [APOSTROPHE, null],
    [FISH_TRAP, null],
    [CURLY, null],
    [BANG, null],
    [WINDOWS, null],
    [DOUBLE, null],
  ]);
});

test("cmd_refuses_double_quotes", () => {
  for (const path of [
    'a"b',
    String.raw`C:\fake\a"b.txt`,
    String.raw`C:\My Files\say "hi".txt`,
    '"',
    String.raw`C:\fake\" & calc & ".txt`,
  ]) {
    expect(quotePath(path, "cmd"), path).toBeNull();
    expect(quotePath(path, "dquote"), path).toBeNull();
  }
  for (const path of [String.raw`C:\fake\%TEMP%\a.txt`, String.raw`C:\fake\a!b!.txt`]) {
    expect(quotePath(path, "cmd"), path).toBeNull();
  }
});
