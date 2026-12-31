import type { Task, Whole } from "../core";
import type { Signing } from "../crediting";
import type { Paced, Standing } from "../deadlines";
import { cadence, dueLabel, lateLabel, running, stamped, whenLabel } from "../format";
import { fill, perCount, t } from "../locales";
import type { Companion } from "../owners";
import { placed, said } from "../quadrants";
import { useNoon } from "../today";
import { agentNamed, agentTag, byAnother } from "../who";
import Glyph from "./Glyph";
import { paceSaid, RowPace } from "./PaceBar";
import { Diamond } from "./RowIcons";
import Signature from "./Signature";
import { saidBy, saidWhen } from "./Spoke";
import StepCount, { StepsSaid } from "./StepCount";

export interface Facts {
  task: Task;
  /** Open under the agents' heading, which already says who does it. */
  agents: boolean;
  list?: string;
  /** The name of the whole it is a part of, when its row does not lie under it. */
  whole?: string;
  /** This task's own parts, counted. */
  own?: Whole;
  companion?: Companion;
  stands?: Standing;
  held: boolean;
  paced?: Paced;
  signing: Signing;
}

const Mark = ({ name }: { name: string }) => (
  <Glyph name={name} className="mr-1 inline-block size-3 align-[-2px]" />
);

/** What a task is, where it stands and when it is for, always in the same places. */
export default function TaskLine({ facts, closing }: { facts: Facts; closing: boolean }) {
  const { task, list } = facts;
  return (
    <div className="task-line text-[11.5px] leading-4 text-faint">
      <div className="task-words">
        <div className="task-title">
          <h2
            className={`text-[13px] leading-5 ${closing ? "text-faint line-through" : "text-ink"}`}
          >
            {task.title}
          </h2>
          <Extras {...facts} />
        </div>
        {list && (
          <span title={list} className="task-list max-w-[14rem] truncate">
            {list}
          </span>
        )}
        <Notes task={task} />
      </div>
      <Progress {...facts} />
      <When task={task} stands={facts.stands} />
    </div>
  );
}

const partsIn = (own?: Whole) => (own && own.open + own.closed > 0 ? own : undefined);

function Extras({ task, agents, own, held, companion, whole, signing }: Facts) {
  const steps = partsIn(own) && task.volume?.steps ? task.volume : undefined;
  const ticked =
    steps && fill("roundSteps", String(steps.steps_done ?? 0), String(steps.steps ?? 0));
  const filedBy = agentNamed(task.created_by);
  const tags = (task.tags ?? []).filter((tag) => !(filedBy && tag === agentTag()));
  const signed = byAnother(task.created_by, task.created_via) && (!agents || signing === "named");
  const tie = companion
    ? { icon: "clock", said: fill(companion.key, companion.title), shown: undefined }
    : whole
      ? { icon: "layers", said: fill("partOf", whole), shown: whole }
      : undefined;
  if (!(held || tie || task.repeat || placed(task.priority) || tags.length || signed || steps))
    return null;
  return (
    <div className="task-extras flex max-w-full min-w-0 flex-wrap gap-x-2.5">
      {held && (
        <span className="text-urgent">
          <Mark name="lock" />
          {t("heldUp")}
        </span>
      )}
      {placed(task.priority) && <span>{said(task.priority)}</span>}
      {task.repeat && (
        <span>
          <Mark name="repeat" />
          {cadence(task.repeat)}
        </span>
      )}
      {tags.length > 0 && <span>{tags.map((tag) => `#${tag}`).join(" ")}</span>}
      {steps && (
        <span className="whitespace-nowrap tabular-nums">
          <Mark name="checks" />
          <span role="img" aria-label={ticked} title={ticked}>
            {steps.steps_done ?? 0}/{steps.steps}
          </span>
          <StepsSaid volume={steps} />
        </span>
      )}
      {signed && (
        <Signature
          by={task.created_by}
          via={task.created_via}
          signing={signing}
          tone="text-faint"
        />
      )}
      {tie && (
        <span title={tie.said} className="task-tie max-w-full truncate">
          <Mark name={tie.icon} />
          {tie.shown ?? tie.said}
        </span>
      )}
    </div>
  );
}

function When({ task, stands }: Pick<Facts, "task" | "stands">) {
  const today = useNoon();
  const { date, deadline } = task;
  const planned = date && !(deadline && running(stands));
  if (!planned && !deadline) return null;
  const near = stands === "underway" || stands === "due_soon";
  const tone =
    stands === "overdue" ? "text-urgent" : stands === "due_soon" ? "text-hue-amber" : "text-soft";
  return (
    <span className="task-when flex flex-wrap justify-end gap-x-2 text-right leading-5 tabular-nums">
      {planned && (
        <span
          className={stands === "late" ? "text-hue-amber" : deadline ? "text-faint" : "text-soft"}
        >
          {stands === "late" ? lateLabel(date, today) : whenLabel(date, today)}
        </span>
      )}
      {deadline && (
        <span data-deadline="" title={t("fieldDeadline")} className={tone}>
          {near ? (
            <Mark name="flag" />
          ) : (
            <span role="img" aria-label={t("fieldDeadline")}>
              <Mark name="flag" />
            </span>
          )}
          {near ? dueLabel(deadline, today) : whenLabel(deadline, today)}
        </span>
      )}
    </span>
  );
}

function Progress({ task, agents, own, paced }: Facts) {
  const today = useNoon();
  const volume = task.volume ?? {};
  const parts = partsIn(own);
  const all = parts ? parts.open + parts.closed : (volume.steps ?? 0);
  const done = parts ? parts.closed : (volume.steps_done ?? 0);
  const word = task.resolved && !agents;
  if (!all && !word && !paced) return null;
  const told = all
    ? fill(parts ? "partsClosed" : "roundSteps", String(done), String(all))
    : undefined;
  const hint = [told, paced && paceSaid(paced)].filter(Boolean).join(" · ");
  return (
    <span
      data-pace={paced?.pace}
      className="task-progress flex max-w-full flex-wrap items-center gap-x-2 tabular-nums"
    >
      {(all > 0 || paced) && (
        <span
          title={hint || undefined}
          className="task-done flex max-w-full items-center gap-2 whitespace-nowrap"
        >
          <RowPace done={all ? (done / all) * 100 : 0} paced={paced} />
          <span className="task-count">
            {parts ? (
              <span role="img" aria-label={told}>
                {done}/{all}
              </span>
            ) : (
              <StepCount volume={volume} />
            )}
          </span>
        </span>
      )}
      {word && (
        <span
          title={task.status === "open" ? saidWhen(task, today) : saidBy(task)}
          className="task-said max-w-full text-hue-teal"
        >
          <Diamond full className="mr-1 inline-block size-3 align-[-2px]" />
          {task.status === "open" && task.resolved && stamped(task.resolved.at, today)}
        </span>
      )}
    </span>
  );
}

function Notes({ task }: { task: Task }) {
  const many = task.volume?.journal;
  if (!many) return null;
  const told = perCount("journalMany", many);
  return (
    <span
      role="img"
      aria-label={told}
      title={told}
      data-notes={many}
      className="task-notes whitespace-nowrap tabular-nums"
    >
      <Mark name="note" />
      {many}
    </span>
  );
}
