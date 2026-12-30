import type { ReactNode } from "react";
import { MILD } from "./Tidied";

/** One thing that waits for the person, whoever left it: what it is, and the way to the window where they decide. */
export default function WaitingRow({
  said,
  see,
  onSee,
}: Readonly<{ said: ReactNode; see: string; onSee: () => void }>) {
  return (
    <>
      <span className="text-soft">{said}</span>
      <button type="button" onClick={onSee} className={MILD}>
        {see}
      </button>
    </>
  );
}
