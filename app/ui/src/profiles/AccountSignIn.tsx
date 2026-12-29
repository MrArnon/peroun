// The default agent's account: its state line and "Sign in…" in Settings, the panel in the card.

export type AccountSignInProps = {
  connection: string;
  place: "row" | "card";
  onSignedIn?: () => void;
};

export function AccountSignIn(_props: AccountSignInProps) {
  return null;
}

export default AccountSignIn;
