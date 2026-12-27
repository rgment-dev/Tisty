import { useEffect, useState } from "react";
import { t } from "../locales";
import { mild } from "./Rows";

const LATE_MS = 5_000;

interface Props {
  readonly again: () => void;
}

/** In the place of what is not known yet, so it is never shown as off or empty. */
export default function StillAsking({ again }: Props) {
  const [late, setLate] = useState(false);
  useEffect(() => {
    const waiting = setTimeout(() => setLate(true), LATE_MS);
    return () => clearTimeout(waiting);
  }, []);
  return (
    <span className="flex items-center gap-2 text-[12.5px] text-faint">
      <span role="status" className="motion-safe:animate-pulse">
        {t("checkingNow")}
      </span>
      {late && (
        <button type="button" onClick={again} className={mild}>
          {t("tryAgain")}
        </button>
      )}
    </span>
  );
}
