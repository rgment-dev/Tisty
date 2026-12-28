import { useEffect, useRef, useState } from "react";
import { onTold } from "../api/events";
import { t } from "../locales";
import { CornerNote, noteTitle } from "./CornerStack";

// Written after the welcome let the person in: said once it is there, and opened only when they ask.
// Kept out of the component, so drawing the window anew in another language does not lose it.
let waiting: string | null = null;

export default function GuideReady({
  held,
  onReady,
  onOpen,
}: {
  /** Something the person is still answering is open: it is told once that is over. */
  held?: boolean;
  onReady: () => void;
  onOpen: (paper: string) => void;
}) {
  const [ready, setReady] = useState(waiting);
  const keep = (paper: string | null) => {
    waiting = paper;
    setReady(paper);
  };
  const told = useRef(onReady);
  told.current = onReady;

  useEffect(() => {
    const heard = onTold("guideReady", (said) => {
      told.current();
      waiting = said.payload;
      setReady(said.payload);
    });
    return () => {
      void heard.then((stop) => stop());
    };
  }, []);

  if (!ready || held) return null;

  return (
    <CornerNote
      testid="guide-ready"
      go={{
        label: t("guideReadyOpen"),
        onClick: () => {
          keep(null);
          onOpen(ready);
        },
      }}
      later={t("guideReadyLater")}
      onLater={() => keep(null)}
    >
      <span className={noteTitle}>{t("guideReady")}</span>
    </CornerNote>
  );
}
