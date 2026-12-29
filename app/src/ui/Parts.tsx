import { type ReactNode, useState } from "react";
import { useAsked } from "../asked";
import { type PartReferences, partsOf, REF_KINDS, type Task, type Whole } from "../core";
import { fill, t } from "../locales";
import { kindCount, kindFigure } from "../refKinds";
import { discardedSaid, leftOpenOf } from "./AgentWord";
import Glyph from "./Glyph";
import StepCount from "./StepCount";

interface Props {
  task: Task;
  whole?: Whole;
  /** What each part points at, by kind. */
  holds?: readonly PartReferences[];
  onAdd?: (title: string) => void;
  beside?: ReactNode;
  onOpen: (id: string) => void;
  onComplete: (id: string, title: string) => void;
  onError?: (problem: unknown) => void;
}

export default function Parts({
  task,
  whole,
  holds,
  onAdd,
  beside,
  onOpen,
  onComplete,
  onError,
}: Props) {
  const parts =
    useAsked(
      () => (whole ? partsOf(task.id) : Promise.resolve([])),
      [task.id, whole?.open, whole?.closed],
      onError,
    ) ?? [];
  const [closedShown, setClosedShown] = useState(false);
  const [adding, setAdding] = useState("");
  const open = parts.filter((one) => one.status === "open");
  const closed = parts.filter((one) => one.status !== "open");

  return (
    <>
      {open.map((part) => (
        <Row
          key={part.id}
          part={part}
          kinds={holds?.find((one) => one.part === part.id)?.kinds}
          onOpen={onOpen}
          onComplete={onComplete}
        />
      ))}
      {closed.length > 0 && (
        <button
          type="button"
          aria-expanded={closedShown}
          onClick={() => setClosedShown(!closedShown)}
          className="flex w-full items-center gap-2.5 rounded-md py-1 pl-[25px] text-left text-[12.5px] text-faint hover:text-ink"
        >
          {fill("partsClosedShown", String(closed.length))}
          <span aria-hidden="true" className="text-[9px]">
            {closedShown ? "▾" : "▸"}
          </span>
        </button>
      )}
      {closedShown &&
        closed.map((part) => (
          <Row
            key={part.id}
            part={part}
            kinds={holds?.find((one) => one.part === part.id)?.kinds}
            onOpen={onOpen}
            onComplete={onComplete}
          />
        ))}
      {(onAdd || beside) && (
        <div className="relative flex items-center gap-2.5 py-1">
          {onAdd && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (adding.trim()) {
                  onAdd(adding.trim());
                  setAdding("");
                }
              }}
              className="flex min-w-0 flex-1 items-center gap-2.5"
            >
              <span className="h-[15px] w-[15px] shrink-0 rounded-full border-[1.5px] border-dashed border-line" />
              <input
                value={adding}
                data-testid="part-add"
                placeholder={t("addPart")}
                aria-label={t("addPart")}
                onChange={(e) => setAdding(e.target.value)}
                className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint"
              />
            </form>
          )}
          {beside}
        </div>
      )}
    </>
  );
}

const setAside = (part: Task) => {
  const said = discardedSaid(part.volume?.steps_discarded);
  return said ? (
    <span data-set-aside="" className="text-faint">
      {` · ${said}`}
    </span>
  ) : null;
};

function Row({
  part,
  kinds,
  onOpen,
  onComplete,
}: {
  part: Task;
  kinds?: PartReferences["kinds"];
  onOpen: (id: string) => void;
  onComplete: (id: string, title: string) => void;
}) {
  const open = part.status === "open";
  const left = open ? leftOpenOf(part) : undefined;

  return (
    <div className="flex flex-wrap items-center gap-x-2.5 py-1 text-[13px]">
      {open ? (
        <button
          type="button"
          data-testid="part-done"
          aria-label={fill("completeIt", part.title)}
          title={fill("completeIt", part.title)}
          onClick={() => onComplete(part.id, part.title)}
          className="h-[15px] w-[15px] shrink-0 rounded-full border-[1.5px] border-faint hover:border-accent"
        />
      ) : (
        <span aria-hidden="true" className="w-[15px] shrink-0 text-center text-accent">
          {part.status === "dropped" ? "⨯" : "✓"}
        </span>
      )}
      <button
        type="button"
        onClick={() => onOpen(part.id)}
        className={`min-w-0 flex-1 truncate rounded-md text-left hover:text-accent ${
          open ? "" : "text-faint line-through"
        }`}
      >
        {part.title}
      </button>
      {part.resolved && open ? (
        <span className="shrink-0 text-[11.5px] text-hue-teal">
          ◆ {t("agentBand")}
          {part.resolved.drop ? null : setAside(part)}
        </span>
      ) : part.volume?.steps ? (
        <span className="shrink-0 text-[11.5px] text-faint">
          <StepCount volume={part.volume} />
        </span>
      ) : null}
      {left && (
        <span data-left-open="" className="basis-full pl-[25px] text-[11.5px] text-hue-amber">
          {left}
        </span>
      )}
      {kinds && (
        <span className="flex basis-full flex-wrap gap-x-2.5 pl-[25px] text-[11.5px] tabular-nums text-faint">
          {REF_KINDS.filter((kind) => kinds[kind]).map((kind) => (
            <span
              key={kind}
              role="img"
              aria-label={kindCount(kind, kinds[kind] ?? 0)}
              title={kindCount(kind, kinds[kind] ?? 0)}
              className="flex items-center gap-1"
            >
              <Glyph name={kindFigure(kind)} className="h-[13px] w-[13px]" />
              {kinds[kind]}
            </span>
          ))}
        </span>
      )}
    </div>
  );
}
