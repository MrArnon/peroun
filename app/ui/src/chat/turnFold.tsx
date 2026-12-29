import { useTurnFold } from "./toolFold";

export default function TurnFold({ turnKey }: { turnKey: string }) {
  const { open, toggle } = useTurnFold(turnKey);
  return (
    <button type="button" className="turn-fold" onClick={toggle}>
      {open ? "Fold all tool details" : "Unfold all tool details"}
    </button>
  );
}
