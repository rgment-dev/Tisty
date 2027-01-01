import { type RefObject, useEffect, useRef } from "react";
import type { Line } from "../agentsSync";
import { t } from "../locales";

interface Props {
  readonly lines: readonly Line[];
  /** Left out where nothing goes: all of it is new. */
  readonly gone?: string;
  /** Left out with the other where nothing replaces them: they are only shown. */
  readonly came?: string;
  /** Whole has no scroll of its own: the window around it scrolls. */
  readonly tall?: boolean | "whole";
  // Opens at the first line that changes, however far down it is.
  readonly jumps?: boolean;
  /** Those that stand out from the rest, by their place. */
  readonly marks?: readonly number[];
  /** A mark under the last line, for who has to tell it was reached. */
  readonly end?: RefObject<HTMLSpanElement | null>;
}

const MARK = { same: " ", tisty: "−", file: "+" } as const;
const TONE = { same: "text-soft", tisty: "text-hue-red", file: "text-hue-green" } as const;

export default function ComparedLines({ lines, gone, came, tall, jumps, marks, end }: Props) {
  const box = useRef<HTMLPreElement>(null);
  const first = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!jumps || !box.current || !first.current) return;
    box.current.scrollTop =
      first.current.offsetTop - box.current.offsetTop - box.current.clientHeight / 3;
  }, [jumps]);
  const firstMoved = lines.findIndex((line) => line.side !== "same");
  const height = tall === "whole" ? "" : `${tall ? "max-h-[55vh]" : "max-h-64"} overflow-auto`;
  return (
    <div className="mt-3 rounded-[10px] border border-hair">
      {(gone || came) && (
        <div className="flex gap-4 border-b border-hair px-3 py-1.5 text-[11.5px] text-faint">
          {gone && <span className="text-hue-red">− {gone}</span>}
          {came && <span className="text-hue-green">+ {came}</span>}
        </div>
      )}
      <pre
        ref={box}
        className={`${height} px-3 py-2 font-mono text-[11.5px] leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere]`}
      >
        {lines.map((line, n) => (
          <span
            // biome-ignore lint/suspicious/noArrayIndexKey: a compared line is told once and never moves
            key={`${n}-${line.side}`}
            ref={n === firstMoved ? first : undefined}
            className={`block ${TONE[line.side]} ${marks?.includes(n) ? "bg-hue-amber/10" : ""}`}
          >
            {MARK[line.side]} {line.text}
          </span>
        ))}
        {end && (
          <span
            ref={end}
            // biome-ignore lint/a11y/noNoninteractiveTabindex: a screen reader that does not scroll gets to the end by Tab
            tabIndex={0}
            className="mt-2 block text-faint"
          >
            {t("pluginRunEnd")}
          </span>
        )}
      </pre>
    </div>
  );
}
