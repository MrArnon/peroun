import type { AgentEvent, AuthMethod } from "../protocol.js";
import { RpcError } from "./connection.js";
import { TEXT } from "./types.js";

const AUTH_REQUIRED = -32000;
const INVALID_PARAMS = -32602;

/** The protocol's sign-in error is any `-32000` the agent answers, whatever its message. */
export const needsSignIn = (e: unknown) =>
  e instanceof RpcError && e.fromAgent && e.code === AUTH_REQUIRED;

const reasonOf = (e: unknown) => (e instanceof Error ? e.message : String(e));

export type SignIn = {
  /** Sends `authRequired` and waits for the owner. */
  ask(): void;
  /** Answers at once; signs in and opens the session again in the background. */
  authenticate(methodId: string): Promise<void>;
};

export function createSignIn(deps: {
  push(e: AgentEvent): void;
  methods(): AuthMethod[];
  /** The agent connection the session runs on: its card signs in there, with no methods. */
  account?: string;
  /** Sends `authenticate` for the method. */
  signIn(methodId: string): Promise<unknown>;
  /** Opens the session again and makes it ready; rejects when it does not open. */
  reopen(): Promise<void>;
  /** False once the session is closing or closed. */
  alive(): boolean;
}): SignIn {
  let state: "idle" | "waiting" | "running" = "idle";

  const ask = () => {
    state = "waiting";
    const account = deps.account;
    deps.push(
      account === undefined
        ? { kind: "authRequired", methods: deps.methods() }
        : { kind: "authRequired", methods: [], account },
    );
  };

  const run = async (methodId: string) => {
    try {
      if (methodId !== "") await deps.signIn(methodId);
      if (!deps.alive()) return;
      await deps.reopen();
      state = "idle";
    } catch (e) {
      if (!deps.alive()) return;
      deps.push({ kind: "notice", text: TEXT.signInFailed(reasonOf(e)) });
      ask();
    }
  };

  return {
    ask,
    async authenticate(methodId) {
      if (state !== "waiting") throw new RpcError(AUTH_REQUIRED, TEXT.busy);
      if (methodId !== "" && !deps.methods().some((m) => m.id === methodId))
        throw new RpcError(INVALID_PARAMS, "Invalid params");
      state = "running";
      void run(methodId);
    },
  };
}
