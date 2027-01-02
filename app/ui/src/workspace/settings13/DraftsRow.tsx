import { useState } from "react";
import { forgetDrafts } from "../../chat/drafts";

export function DraftsRow() {
  const [done, setDone] = useState(false);
  return (
    <div className="settings-row">
      <button
        type="button"
        onClick={() => {
          forgetDrafts();
          setDone(true);
        }}
      >
        Forget unsent drafts
      </button>
      <p role="status" className="settings-hint">
        {done ? "Unsent drafts forgotten" : ""}
      </p>
    </div>
  );
}

export default DraftsRow;
