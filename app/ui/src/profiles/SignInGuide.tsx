// The guide beside a sign-in that waits: its steps, the code field and the terminal's state.
import type { JSX } from "react";

export type GuideProps = {
  connection: string;
  target:
    | { loginId: string; printed: string | null }
    | { ptyId: string; title: string; login: boolean; choiceId: string | null };
  // "again": the parent starts the sign-in anew (a new run, or a new terminal sign-in).
  onEnd: (how: "done" | "closed" | "again") => void;
};

export default function SignInGuide(_props: GuideProps): JSX.Element | null {
  return null;
}
