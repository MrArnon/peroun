// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, render } from "@testing-library/react";
import type { PlanLimit } from "../../src/agent-types";
import { PlanLimitsSlot } from "../../src/chat/planLimits/PlanLimitsSlot";
import { notePlan } from "../../src/chat/planSeen";

// Local wall-clock times, so "today" holds in whatever zone the tests run.
export const NOW = new Date(2027, 0, 5, 12, 0, 0);
export const secs = (d: Date) => Math.floor(d.getTime() / 1000);
export const TODAY_2140 = secs(new Date(2027, 0, 5, 21, 40));
export const TOMORROW_0915 = secs(new Date(2027, 0, 6, 9, 15));
export const PAST_1100 = secs(new Date(2027, 0, 5, 11, 0));
export const SEEN_1204 = new Date(2027, 0, 5, 12, 4).getTime();

export function limit(over: Partial<PlanLimit> = {}): PlanLimit {
  return {
    window: "fiveHour",
    label: null,
    usedPercent: 38,
    status: "allowed",
    resetsAt: TODAY_2140,
    seenAt: SEEN_1204,
    ...over,
  };
}

const SPACE = "[\\s\\u00a0\\u202f]?";
const MERIDIEM = `${SPACE}(?:[AaPp]\\.?[Mm]\\.?)`;

// Either clock: "21:40" or "9:40 PM".
export function clock(h: number, m: number): string {
  const mm = String(m).padStart(2, "0");
  const h12 = h % 12 === 0 ? 12 : h % 12;
  return `(?:0?${h12}:${mm}${MERIDIEM}|${String(h).padStart(2, "0")}:${mm}|${h}:${mm})`;
}

export function resetPhrase(text: string): string {
  return /resets\s+(.*?)\s*(?:[·;|]|$)/.exec(text)?.[1] ?? "";
}

export function withoutTime(phrase: string, h: number, m: number): string {
  return phrase
    .replace(new RegExp(clock(h, m)), "")
    .replace(new RegExp(MERIDIEM, "g"), "")
    .replace(/[\s,]+/g, " ")
    .trim();
}

let n = 0;
export function nextSession(): string {
  n += 1;
  return `s-fake-plan-${n}`;
}

export function feed(
  sessionKey: string,
  access: "plan" | "usage" | "unknown" | null,
  limits: PlanLimit[] | null,
  plan: string | null = null,
): void {
  act(() => {
    if (access) notePlan(sessionKey, { kind: "planAccess", access, plan } as never);
    if (limits) notePlan(sessionKey, { kind: "planLimits", limits } as never);
  });
}

export function renderLine(sessionKey: string, connection = "conn-fake-line") {
  return render(<PlanLimitsSlot sessionKey={sessionKey} connection={connection} place="line" />);
}

export function renderRow(connection: string, kind?: string) {
  return render(<PlanLimitsSlot connection={connection} kind={kind} place="row" />);
}

export function css(): string {
  const url = import.meta.url.replace(
    /tests\/p10-plan-limits\/helpers\.tsx$/,
    "src/chat/planLimits/planLimits.css",
  );
  return (readFileSync(fileURLToPath(url), "utf8") as string).replace(/\/\*[\s\S]*?\*\//g, "");
}

export function rules(text: string): { selector: string; body: string }[] {
  const out: { selector: string; body: string }[] = [];
  let i = 0;
  while (i < text.length) {
    const open = text.indexOf("{", i);
    if (open < 0) break;
    const head = text.slice(i, open);
    const prelude = head.slice(head.lastIndexOf(";") + 1).trim();
    let depth = 0;
    let close = open;
    for (; close < text.length; close++) {
      if (text[close] === "{") depth++;
      else if (text[close] === "}" && --depth === 0) break;
    }
    const inner = text.slice(open + 1, close);
    if (prelude.startsWith("@")) out.push(...rules(inner));
    else out.push({ selector: prelude.replace(/\s+/g, " "), body: inner });
    i = close + 1;
  }
  return out;
}

const COLOURED =
  /(?:^|[;\s{])(?:color|background(?:-color)?|border(?:-[a-z]+)?-color|border(?:-[a-z]+)?|outline(?:-color)?)\s*:[^;]*var\(--/;

// Selectors of the coloured rules that match the element or something inside it.
export function colouredSelectors(root: Element): Set<string> {
  const els = [root, ...Array.from(root.querySelectorAll("*"))];
  const out = new Set<string>();
  for (const { selector, body } of rules(css())) {
    if (!COLOURED.test(body)) continue;
    for (const one of selector.split(",")) {
      const plain = one
        .trim()
        .replace(/::?(?:hover|focus(?:-visible|-within)?|active|before|after)\b/g, "");
      if (!plain) continue;
      try {
        if (els.some((el) => el.matches(plain))) out.add(one.trim());
      } catch {
        // A selector jsdom cannot parse says nothing either way.
      }
    }
  }
  return out;
}
