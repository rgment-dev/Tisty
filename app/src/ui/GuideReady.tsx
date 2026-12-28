import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { onTold } from "../api/events";
import { t } from "../locales";
import { CornerNote, noteTitle } from "./CornerStack";

// Written after the welcome let the person in: said once it is there, and opened only when they ask.
// Kept out of the component, so drawing the window anew in another language does not lose it.
let waiting: string | null = null;

const DOES_SOMETHING =
  'button, a, input, textarea, select, summary, [contenteditable="true"], [role="button"], [role="checkbox"], [role="tab"], [role="menuitem"]';

export default function GuideReady({
  held,
  arrived = false,
  place,
  onReady,
  onOpen,
}: {
  /** Something the person is still answering is open: it is told once that is over. */
  held?: boolean;
  /** The person has just come in for the first time: the guide opens by itself if they have begun nothing else. */
  arrived?: boolean;
  /** Where the window stands, told apart from any other place. */
  place?: string;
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

  const begun = useRef(false);
  const from = useRef<string>(undefined);
  useEffect(() => {
    if (!arrived) return;
    const typed = () => {
      begun.current = true;
    };
    const pressed = ({ target }: MouseEvent) => {
      if (target instanceof Element && target.closest(DOES_SOMETHING)) begun.current = true;
    };
    window.addEventListener("input", typed, true);
    window.addEventListener("click", pressed, true);
    return () => {
      window.removeEventListener("input", typed, true);
      window.removeEventListener("click", pressed, true);
    };
  }, [arrived]);

  // Before it is painted, so the note is not seen for a moment on its way to opening.
  useLayoutEffect(() => {
    // A copy asked for from the viewer may have opened under the welcome, and it stays in front.
    from.current ??= place;
    if (from.current !== place) begun.current = true;
    if (!arrived) return;
    if (!ready || held || begun.current) return;
    begun.current = true;
    if (document.querySelector('[role="dialog"]')) return;
    waiting = null;
    setReady(null);
    onOpen(ready);
  });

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
