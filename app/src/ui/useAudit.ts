import { useEffect, useRef, useState } from "react";
import { checked, type Reviewed } from "../core";
import { useKnocking } from "../knocking";

/** What the last look at the store found, looked at again once a computer is answered for. */
export function useAudit(): [Reviewed | null, (audit: Reviewed) => void] {
  const [audit, setAudit] = useState<Reviewed | null>(null);
  const { answered } = useKnocking();
  const before = useRef(answered);
  useEffect(() => {
    if (answered === before.current) return;
    let live = true;
    checked()
      .then((now) => {
        if (live) setAudit(now);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [answered]);
  return [audit, setAudit];
}
