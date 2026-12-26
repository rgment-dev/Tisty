import { useEffect, useState } from "react";
import { useComing, useStuck } from "../coming";
import type { Carrying, CloudStatus } from "../core";
import { useLeftForLater } from "../deciding";
import { causes, footing } from "../footing";
import { useKnocking } from "../knocking";
import { offlineNow } from "../syncSaid";
import { useMinute } from "../today";

export function useFoot(state: Carrying | null, status: CloudStatus | null, mine = false) {
  const [offline, setOffline] = useState(offlineNow);
  const coming = useComing();
  const stuck = useStuck();
  const { waiting } = useKnocking();
  const later = useLeftForLater();
  const now = useMinute().getTime() / 1000;
  useEffect(() => {
    const online = () => setOffline(offlineNow());
    window.addEventListener("online", online);
    window.addEventListener("offline", online);
    return () => {
      window.removeEventListener("online", online);
      window.removeEventListener("offline", online);
    };
  }, []);
  const seen = {
    state,
    status,
    coming,
    mine,
    offline,
    knocked: waiting.length > 0,
    putOff: later.length,
    asking: [
      ...waiting.map((one) => `knock|${one.id}|${one.signs ?? ""}`),
      ...later.map((id) => `later|${id}`),
    ],
    stuck,
    now,
  };
  const foot = footing(seen);
  return { foot, causes: causes(seen, foot), coming, stuck };
}
