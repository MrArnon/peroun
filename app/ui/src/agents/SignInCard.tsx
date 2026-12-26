import type { AuthMethod } from "../agent-types";
// A placeholder until its view lands.
export default function SignInCard(_props: {
  methods: AuthMethod[];
  onSignIn(methodId: string): void;
  onRetry(): void;
}) {
  return null;
}
