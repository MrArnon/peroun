---
id: P9-T15
title: "Notifications"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T02]
test_commit: 730aa5480c3fbcdeaa6328a2def26346728da1b6
feat_commit: c2d75708d03a0cb50c55c9c29e02cf1c1d313fb6
---

# P9-T15: Notifications

Lane F. Spec: Goal 13, Research R6, Design 13, Decisions 28 to 30, 43 and 51. The owner got one
notification and never another, not even the test one, with the system's settings allowing them;
and asked for a setting to notify while Peroun is in front, off by default, with notifications by
default only when Peroun is not in front.

## Cause

On macOS the notification library Peroun's plugin uses shows a banner only while the app is not the
front app: its delegate never answers "present while frontmost" (`mac-notification-sys` 0.6.16,
P9-S1 E5), so the system files the notification in its list without a banner. Peroun sends while its
window is focused whenever the session's tab is not showing (`notify.ts:58`), and the test button is
always pressed with Peroun in front; only the one notification sent while Peroun was in the
background showed. Nothing told the owner. P9-S1 E5 found no further cause for notifications lost
while Peroun is behind: the library's delegate has delivery and activation only; `set_application`
runs once per process and keeps the configured id in a release build (the plugin's later calls fail
and are ignored; under the development server every notification posts as the terminal's); a send
is fire-and-forget. A banner missing with Peroun behind is a P2-T16 row.

## Files

- Modify: `app/ui/src/notify.ts`, `app/ui/src/workspace/{attention.ts,SettingsView.tsx}`,
  `app/ui/src/workspace/toast/NoticeSlot.tsx`
- Create: `app/ui/src/workspace/toast/{notices.ts,toast.css}` (inside the `NoticeSlot` chunk; the
  first chunk holds only P9-T02's `signal.ts`)
- Create tests: `app/ui/tests/p9-notify/**`; delete `app/ui/tests/interfaces-9/lane-f.test.ts`
- Changelog: `changelog.d/notifications-in-front.added.md`,
  `changelog.d/notifications-rule.fixed.md`

## Behaviour

### The rule

`notifyAttention(title, state, visible, sessionKey)` (the workspace passes the key since P9-T02):

| Window focused | Session visible | "Also notify while Peroun is in front" | Result |
| --- | --- | --- | --- |
| no | any | any | system notification |
| yes | yes | any | nothing |
| yes | no | off (default) | nothing |
| yes | no | on | system notification, and `raiseNotice({ sessionKey, title, state })` |

The master switch "Notify me when a session needs me or finishes" still governs all of it. A
failure is recorded as today. `notify.ts` imports `signal.ts` only, never the notice list.

### The in-window notice

`NoticeSlot` (loaded by the workspace on the first ask, P9-T02's wire) gets the workspace's last
`NOTICES_MAX` asks, each with its rising `seq`; an ask whose `seq` it has not shown is new, one it
has shown is never shown again. It keeps the notices in `notices.ts`: at most `NOTICES_MAX` (3), the
oldest dropped first; each shows for `NOTICE_MS` (8,000 ms; the timer pauses while the pointer or
focus is on it), at the window's top right, in a `role="status"` region: the session's name (cleaned
as the system notification's title), its state word ("needs your input", "finished", "failed") and a
"Show" button that calls `onShow` with its session key, then closes it; a close button. Tokens in
both themes; motion only without reduced motion. It carries no text from the chat.

### Settings

Under the master switch, a second switch "Also notify while Peroun is in front", off by default,
stored as `peroun.notifications.inFront` like the master switch, disabled while the master is off.
The hint: "By default you are notified only while Peroun is in the background. On macOS, banners
show only then; while Peroun is in front, notices show inside its window."

### The test

"Send a test notification" starts a countdown: the button becomes "Sending in 5…" down to 1, with a
"Cancel" button, then sends (`TEST_NOTIFY_DELAY_S`, 5 s); with the in-front switch on it sends at
once and also raises an in-window notice (session key `""`, no "Show"). The result line shows the
answer as today, except that on macOS `sent` reads "Handed to the system" (P9-S1 E5: the plugin
spawns the send and drops its result, and the library waits at most 2 s for delivery and reports
nothing, so Peroun cannot know it was shown), and on macOS, when the window was focused at the
send, adds: "Peroun was in front, so macOS may have put it in the notification list without a
banner."

## Interfaces

```ts
// app/ui/src/notify.ts
export function notifyAttention(title: string, state: Attention, visible: boolean,
  sessionKey: string): Promise<void>;
export function sendTestNotification(opts?: { delayS?: number; signal?: AbortSignal;
  onTick?: (left: number) => void }): Promise<TestResult & { inFront: boolean }>;
// app/ui/src/workspace/attention.ts
export const NOTIFY_IN_FRONT_KEY = "peroun.notifications.inFront";
export function notifyInFront(): boolean;
export function setNotifyInFront(on: boolean): void;
// app/ui/src/workspace/toast/signal.ts (P9-T02, frozen)
export type NoticeAsk = { sessionKey: string; title: string; state: Attention };
export type ShownAsk = NoticeAsk & { seq: number };
export function raiseNotice(n: NoticeAsk): void;
export function onNoticeAsked(cb: (n: NoticeAsk) => void): () => void;
// app/ui/src/workspace/toast/NoticeSlot.tsx (lazy)
export default function NoticeSlot(props: { asks: ShownAsk[];
  onShow: (sessionKey: string) => void }): JSX.Element | null;
// app/ui/src/releaseLimits.ts
export const NOTICE_MS = 8_000;
export const NOTICES_MAX = 3;
export const TEST_NOTIFY_DELAY_S = 5;
```

Tests mock `windowIsFocused` and `notifySend`; nothing reaches the system.

## Tests

- `notify_rule_by_focus_visibility_and_setting`: the table's four rows, and the master switch off
  sending nothing in any row.
- `in_front_setting_is_off_by_default`: no stored value reads off; blocked storage keeps the choice
  for the run.
- `in_front_raises_a_notice_too`: the fourth row calls `raiseNotice` once with the session's key,
  title and state.
- `notices_carry_the_state_only`: a notice's text is the title and the state word, nothing else.
- `notices_are_capped_and_expire`: a fourth notice drops the first; one expires at 8,000 ms, not
  7,999 ms, and not while hovered.
- `show_focuses_the_session`: "Show" calls `onShow` with the key and closes the notice.
- `test_waits_with_a_countdown`: with fake timers the button counts 5 to 1 and sends at 5 s.
- `test_cancel_sends_nothing`.
- `test_sends_at_once_with_the_in_front_setting`.
- `macos_result_line_explains_the_list`: on macOS with the window focused at the send, the result
  line adds the sentence; elsewhere it does not.

## Steps

- [x] Test author: the tests above; commit `test(P9-T15)`.
- [x] Implementer until green; `cargo xtask check`; `feat(P9-T15)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate, the `notify`, `NoticeSlot` and
  `SettingsView` budgets.
