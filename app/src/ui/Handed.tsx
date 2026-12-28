import type { Task } from "../core";
import { fill, t } from "../locales";
import { handedOver, noteLines } from "../owners";
import { clientNamed } from "../who";
import Glyph from "./Glyph";

const WHY_LINES = 2;

interface Props {
  task: Task;
  onSeen: () => void;
  onHandBack: () => void;
  compact?: boolean;
}

/** An agent handed its task to the person: already theirs, said once so it does not slip by. */
export default function Handed({ task, onSeen, onHandBack, compact }: Props) {
  if (!handedOver(task)) return null;
  const named = clientNamed(task.handed?.via);
  const why = noteLines(task, task.handed?.entry, WHY_LINES);
  const seat =
    "flex shrink-0 items-center gap-1 whitespace-nowrap rounded-md px-1.5 py-px hover:bg-line";
  return (
    <div
      data-handed=""
      className={
        compact
          ? "mt-1 text-[11.5px]"
          : "mt-3 mb-4 rounded-md border border-hue-teal/40 bg-hue-teal/10 px-2.5 py-2 text-[12.5px]"
      }
    >
      <p className="font-medium text-hue-teal">
        <Glyph name="swap" className="mr-1 inline-block size-3 align-[-2px]" />
        {named ? fill("agentNamedHandedYou", named) : t("agentHandedYou")}
        {why.length > 0 && <span className="font-normal text-soft"> · {why[0]}</span>}
      </p>
      {why.length > 1 && (
        <div className="mt-1 border-l-2 border-hue-teal/40 pl-2 text-soft">
          {why.slice(1).map((line, at) => (
            <p key={`${at}:${line}`} className={compact ? "truncate" : undefined}>
              {line}
            </p>
          ))}
        </div>
      )}
      <div className="mt-1 flex flex-wrap items-center gap-x-1.5 gap-y-1">
        <button
          type="button"
          tabIndex={compact ? -1 : undefined}
          onKeyDown={(e) => e.stopPropagation()}
          onClick={(e) => {
            e.stopPropagation();
            onSeen();
          }}
          className={`${seat} font-medium text-accent`}
        >
          {!compact && <span aria-hidden="true">✓</span>} {t("gotIt")}
        </button>
        <button
          type="button"
          tabIndex={compact ? -1 : undefined}
          title={fill("handBackIt", task.title)}
          onKeyDown={(e) => e.stopPropagation()}
          onClick={(e) => {
            e.stopPropagation();
            onHandBack();
          }}
          className={`${seat} text-soft hover:text-ink`}
        >
          {!compact && <span aria-hidden="true">↩</span>} {t("handBack")}
        </button>
      </div>
    </div>
  );
}
