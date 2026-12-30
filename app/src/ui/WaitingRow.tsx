import type { ReactNode } from "react";
import { MILD } from "./Tidied";

/** One thing that waits for the person, whoever left it: what it is, and the way to the window where they decide. */
export default function WaitingRow({
  said,
  see,
  onSee,
  short,
}: Readonly<{
  said: ReactNode;
  see: string;
  onSee: () => void;
  /** Words of somebody else's choosing stay on one line, and whole under the pointer. */
  short?: boolean;
}>) {
  return (
    <>
      <span
        className={`text-soft ${short ? "max-w-[min(100%,34rem)] truncate" : ""}`}
        title={short && typeof said === "string" ? said : undefined}
      >
        {said}
      </span>
      <button type="button" onClick={onSee} className={MILD}>
        {see}
      </button>
    </>
  );
}
