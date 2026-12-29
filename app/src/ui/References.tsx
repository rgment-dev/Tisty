import { type ClipboardEvent, type MouseEvent, useCallback, useState } from "react";
import {
  copied,
  type KeptReference,
  openLink,
  type References as Pointing,
  type Reference,
  revealed,
  type Task,
  taskReferenceMove,
  taskReferencePut,
  taskReferenceRemove,
} from "../core";
import { useDeskActsIfAny } from "../desk";
import { orderedSteps, stepNumber } from "../layered";
import { fill, t } from "../locales";
import { detailOf, isOfTisty, kindFigure, kindWord, nameOf, wordsOf } from "../refKinds";
import Glyph from "./Glyph";
import Menu, { type Choice } from "./Menu";
import type { Anchor } from "./menuKeys";
import ReferenceForm from "./ReferenceForm";
import ResumeSession from "./ResumeSession";
import Section from "./Section";

interface Props {
  task: Task;
  /** The step in view, whose references are the ones listed and added. */
  step?: string;
  /** The task this one is a part of. */
  whole?: { id: string; title: string };
  found: Pointing | null;
  onAgain: () => void;
  onDoc?: (id: string) => void;
  onTask?: (id: string) => void;
  onError?: (problem: unknown) => void;
}

type Asking =
  { at: "add"; first?: string } | { at: "change" | "resume"; id: string } | { at: "nothing" };

const KEY_SAID = { cut: "referKeyCut", left: "referKeyLeft" } as const;

const NOTHING: Asking = { at: "nothing" };

export default function References({
  task,
  step,
  whole,
  found,
  onAgain,
  onDoc,
  onTask,
  onError,
}: Readonly<Props>) {
  const [asking, setAsking] = useState<Asking>(NOTHING);
  const [kept, setKept] = useState<KeptReference>({});
  const [menu, setMenu] = useState<{ on: Reference; at: Anchor } | null>(null);
  const desk = useDeskActsIfAny();
  const own = found?.own ?? [];
  const agents = found?.agents ?? {};
  const shown = step ? own.filter((one) => one.step === step) : own;
  const called = (one: Reference) => agents[one.agent ?? ""] ?? "";
  const takes = task.status !== "dropped" && !task.hidden;

  const settled = useCallback(
    (told: KeptReference = {}) => {
      setAsking(NOTHING);
      setKept(told);
      onAgain();
      desk?.carries.current?.changed();
    },
    [desk, onAgain],
  );
  const acting = (act: Promise<unknown>) =>
    void act.then(() => settled()).catch((problem) => onError?.(problem));

  const pasted = (event: ClipboardEvent) => {
    const into = event.target as HTMLElement;
    const text = event.clipboardData.getData("text/plain").trim();
    if (!takes || !text || into.closest("input, textarea, select, [contenteditable]")) return;
    event.preventDefault();
    event.stopPropagation();
    // What is refused stays in the field, which says why.
    taskReferencePut(task.id, step, { text })
      .then(settled)
      .catch(() => setAsking({ at: "add", first: text }));
  };

  const choicesOf = (one: Reference): Choice[] => {
    const places: Choice[] = [
      ...(one.step
        ? [{ key: "task", label: t("referMoveTask"), onPick: () => sent(one, task.id) }]
        : []),
      ...(whole ? [{ key: whole.id, label: whole.title, onPick: () => sent(one, whole.id) }] : []),
      ...orderedSteps(task)
        .filter((at) => at.id !== one.step)
        .map((at, index) => ({
          key: at.id,
          label: fill("layerStepNumbered", String(stepNumber(task, at.id)), at.text),
          apart: index === 0 && Boolean(one.step || whole),
          onPick: () => sent(one, task.id, at.id),
        })),
    ];
    const isKept = one.from === "reference";
    return [
      ...(one.resume ? [resumeChoice(one)] : []),
      {
        key: "copy",
        label: t("referCopy"),
        onPick: () => void copied(wordsOf(one)).catch((problem) => onError?.(problem)),
      },
      ...(takes && !isOfTisty(one)
        ? [
            {
              key: "change",
              label: t("referChange"),
              onPick: () => setAsking({ at: "change", id: one.id }),
            },
          ]
        : []),
      ...(takes && isKept && places.length > 0
        ? [{ key: "move", label: t("referMove"), into: { label: t("referMove"), choices: places } }]
        : []),
      ...(takes && isKept
        ? [
            {
              key: "remove",
              label: t("referRemove"),
              apart: true,
              onPick: () => acting(taskReferenceRemove(task.id, one.id)),
            },
          ]
        : []),
    ];
  };
  const sent = (one: Reference, to: string, on?: string) =>
    acting(taskReferenceMove(task.id, one.id, to, on));
  const resumeChoice = (one: Reference): Choice => ({
    key: "resume",
    label: fill("referResume", called(one)),
    onPick: () => setAsking({ at: "resume", id: one.id }),
  });

  if (!found || (!takes && shown.length === 0)) return null;

  const openOf = (one: Reference): (() => void) | undefined => {
    if (one.gone) return undefined;
    if (one.resume) return () => setAsking({ at: "resume", id: one.id });
    return reach(one, onDoc, onTask, onError);
  };

  return (
    <section aria-label={t("left")} tabIndex={-1} onPaste={pasted} className="outline-none">
      <Section
        label={t("left")}
        note={step ? fill("layerStepN", String(stepNumber(task, step) ?? "")) : undefined}
      />
      <ul className="flex flex-col">
        {shown.map((one) => (
          <li key={`${one.id}-${one.step ?? ""}`}>
            {asking.at === "change" && asking.id === one.id ? (
              <ReferenceForm
                task={task.id}
                step={one.step}
                changing={one}
                agents={agents}
                onKept={settled}
                onCancel={() => setAsking(NOTHING)}
              />
            ) : (
              <Row
                one={one}
                agents={agents}
                step={step ? undefined : stepNumber(task, one.step)}
                onOpen={openOf(one)}
                onMenu={(at) => setMenu({ on: one, at })}
              />
            )}
            {asking.at === "resume" && asking.id === one.id && one.resume && (
              <ResumeSession
                agent={called(one)}
                line={one.resume.line}
                inItsFolder={one.resume.in_its_folder}
                onClose={() => setAsking(NOTHING)}
                onError={onError}
              />
            )}
          </li>
        ))}
      </ul>
      {(kept.key || kept.raised) && (
        <p role="alert" className="mt-1.5 text-[11.5px] leading-relaxed text-hue-amber">
          {t(kept.key ? KEY_SAID[kept.key] : "referRaised")}
        </p>
      )}
      {takes &&
        (asking.at === "add" ? (
          <ReferenceForm
            key={asking.first}
            task={task.id}
            step={step}
            first={asking.first}
            agents={agents}
            onKept={settled}
            onCancel={() => setAsking(NOTHING)}
          />
        ) : (
          <button
            type="button"
            onClick={() => setAsking({ at: "add" })}
            className="mt-1 rounded-md py-1 text-left text-[11.5px] text-faint hover:text-ink"
          >
            + {t("referAdd")}
          </button>
        ))}
      {menu && (
        <Menu
          at={menu.at}
          label={t("referDoings")}
          choices={choicesOf(menu.on)}
          foot={menu.on.from === "link" ? t("referInWords") : undefined}
          onClose={() => setMenu(null)}
        />
      )}
    </section>
  );
}

function Row({
  one,
  agents,
  step,
  onOpen,
  onMenu,
}: Readonly<{
  one: Reference;
  agents: Pointing["agents"];
  step?: number | null;
  onOpen?: () => void;
  onMenu: (at: Anchor) => void;
}>) {
  const asked = (event: MouseEvent) => {
    event.preventDefault();
    const box = event.currentTarget.getBoundingClientRect();
    // Asked from the keyboard, the event has no place of its own.
    const placed = event.clientX > 0 || event.clientY > 0;
    onMenu(placed ? { x: event.clientX, y: event.clientY } : { x: box.left, y: box.bottom });
  };
  return (
    <div className="group relative">
      <button
        type="button"
        title={wordsOf(one)}
        aria-disabled={onOpen ? undefined : true}
        onClick={onOpen}
        onContextMenu={asked}
        className={`-mx-1.5 grid w-[calc(100%+12px)] grid-cols-[18px_minmax(0,1fr)_fit-content(50%)] items-center gap-2 rounded-md px-1.5 py-1 text-left text-[13px] hover:bg-hover ${
          onOpen ? "cursor-pointer" : "cursor-default"
        }`}
      >
        <span role="img" aria-label={kindWord(one.kind)} title={kindWord(one.kind)}>
          <Glyph name={kindFigure(one.kind)} className="h-[15px] w-[15px] text-faint" />
        </span>
        <span className={`truncate ${one.gone ? "text-faint" : "text-ink"}`}>{nameOf(one)}</span>
        <span className="truncate text-[11.5px] text-faint group-focus-within:pr-5 group-hover:pr-5">
          {detailOf(one, agents, step)}
        </span>
      </button>
      <button
        type="button"
        aria-label={fill("referOf", nameOf(one))}
        aria-haspopup="menu"
        onClick={asked}
        className="absolute top-1/2 right-0 flex h-5 w-5 -translate-y-1/2 items-center justify-center rounded-md text-faint opacity-0 hover:text-ink group-focus-within:opacity-100 group-hover:opacity-100"
      >
        <span aria-hidden="true">⋯</span>
      </button>
    </div>
  );
}

const reach = (
  { kind, target }: Reference,
  onDoc?: (id: string) => void,
  onTask?: (id: string) => void,
  onError?: (problem: unknown) => void,
): (() => void) | undefined => {
  if (!target) return undefined;
  const slip = (problem: unknown) => onError?.(problem);
  const doc = /^tisty:doc\/([^#]+)/.exec(target)?.[1];
  if (doc) return onDoc && (() => onDoc(doc));
  const task = /^tisty:task\/([^#]+)/.exec(target)?.[1];
  if (task) return onTask && (() => onTask(task));
  if (/^https?:/i.test(target)) return () => void openLink(target).catch(slip);
  return kind === "file" ? () => void revealed(decodeURI(target)).catch(slip) : undefined;
};
