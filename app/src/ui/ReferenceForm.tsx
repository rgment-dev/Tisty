import { useEffect, useId, useState } from "react";
import { useAttended } from "../attended";
import {
  docs,
  type Filed,
  type KeptReference,
  REF_KINDS,
  type ReadReference,
  type Reference,
  type RefKind,
  type Task,
  type TypedReference,
  taskReferenceChange,
  taskReferencePut,
  taskReferenceRead,
} from "../core";
import { docsAsked, named } from "../jumping";
import { t, type Word } from "../locales";
import { COMMON, kindFigure, kindWord, OF_TISTY, wordsOf } from "../refKinds";
import { plainly } from "../refusal";
import Glyph from "./Glyph";
import Menu from "./Menu";
import type { Anchor } from "./menuKeys";
import { optionOf, type Pickable, PickList, usePicker } from "./Picker";
import { searchField } from "./searchField";
import { useFoundTasks } from "./TaskPick";

interface Props {
  task: string;
  step?: string;
  /** What was already pasted. */
  first?: string;
  changing?: Reference;
  agents: Readonly<Record<string, string>>;
  onKept: (told: KeptReference) => void;
  onCancel: () => void;
}

const SETTLES = 150;
const FOUND = 5;
const FIRST_AGENT = "claude-code";
const NOT_A_LINK = "referNotALink";

const PASTED: Partial<Record<RefKind, Word>> = {
  ticket: "referPasteTicket",
  commit: "referPasteCommit",
  branch: "referPasteBranch",
  worktree: "referPasteWorktree",
  session: "referPasteSession",
  other: "referPasteOther",
};

const ADDRESS = /^[a-z][a-z\d+.-]*:\S*$/i;

const useRead = (task: string, step: string | undefined, typed: TypedReference | null) => {
  const [held, setHeld] = useState<{ of: string; read: ReadReference } | null>(null);
  const asked = typed && JSON.stringify(typed);
  useEffect(() => {
    if (!asked) return;
    let live = true;
    const asking = window.setTimeout(() => {
      taskReferenceRead(task, step, JSON.parse(asked) as TypedReference)
        .then((read) => live && setHeld({ of: asked, read }))
        .catch(() => {});
    }, SETTLES);
    return () => {
      live = false;
      window.clearTimeout(asking);
    };
  }, [task, step, asked]);
  // The last answer stays until the next one, so what is under the field does not blink on every key.
  return { read: (asked && held?.read) || null, isOfNow: held?.of === asked };
};

const useDocs = (wanted: boolean): Filed[] => {
  const [all, setAll] = useState<Filed[] | null>(null);
  useEffect(() => {
    if (!wanted || all) return;
    docs()
      .then((papers) => setAll(papers.docs.filter((one) => !one.away)))
      .catch(() => setAll([]));
  }, [wanted, all]);
  return all ?? [];
};

/** One field for whatever it is: a link says what it is by itself, and words look for a document or a task. */
export default function ReferenceForm({
  task,
  step,
  first = "",
  changing,
  agents,
  onKept,
  onCancel,
}: Readonly<Props>) {
  const [text, setText] = useState(changing ? wordsOf(changing) : first);
  const [chosen, setChosen] = useState<RefKind | undefined>();
  const [title, setTitle] = useState<string | undefined>(changing?.title);
  const [agent, setAgent] = useState(FIRST_AGENT);
  const [refused, setRefused] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [kinds, setKinds] = useState<Anchor | null>(null);
  const field = useAttended<HTMLInputElement>();
  const said = text.trim();
  // Another session is another reference, a name has no place, and what is written keeps its own in the text.
  const hasPlace =
    !changing ||
    (changing.kind !== "session" &&
      changing.from !== "link" &&
      Boolean(changing.target ?? changing.commit ?? changing.branch));
  const only = useAttended<HTMLInputElement>(!hasPlace);

  const typed: TypedReference = {
    text: said,
    kind: chosen,
    ...(chosen === "session" && { agent }),
  };
  const { read, isOfNow } = useRead(task, step, said && !changing ? typed : null);
  const seeks =
    Boolean(said) && !changing && !chosen && !ADDRESS.test(said) && read?.refused === NOT_A_LINK;
  const kind = chosen ?? changing?.kind ?? read?.kind ?? "other";
  const names = !OF_TISTY.includes(kind);
  const isRead = Boolean(changing || (read && !read.refused));
  // Not answered yet, it is sent all the same: whoever keeps it says yes or no.
  const canSend = Boolean(said) && !seeks && !(isOfNow && read?.refused);
  const why = seeks
    ? null
    : (refused ?? (isOfNow && read?.refused ? plainly({ code: read.refused }) : null));

  const keeps = (act: Promise<KeptReference>) => {
    if (sending) return;
    setSending(true);
    setRefused(null);
    act
      .then(onKept)
      .catch((problem) => setRefused(plainly(problem)))
      .finally(() => setSending(false));
  };
  const save = () => {
    const own = names ? title?.trim() : undefined;
    if (!changing) return keeps(taskReferencePut(task, step, { ...typed, title: own }));
    // A link only written in the text becomes a reference once somebody says something of it.
    if (changing.from === "link")
      return keeps(taskReferencePut(task, step, { text: said, kind, title: own }));
    keeps(
      taskReferenceChange(task, changing.id, {
        text: said === wordsOf(changing) ? "" : said,
        kind: chosen,
        title: own === changing.title ? undefined : own,
      }),
    );
  };

  const choose = (one: RefKind) => {
    setChosen(one);
    setRefused(null);
    field.current?.focus();
  };
  const placeholder = chosen ? t(PASTED[chosen] ?? "referPasteLink") : t("referField");

  return (
    <form
      aria-label={t(changing ? "referChange" : "referAdd")}
      className="my-1 flex flex-col gap-1.5 rounded-[10px] border border-hair p-1.5 text-[13px]"
      onSubmit={(event) => {
        event.preventDefault();
        if (canSend) save();
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || event.defaultPrevented) return;
        event.preventDefault();
        event.stopPropagation();
        onCancel();
      }}
    >
      {hasPlace && (
        <Seeking
          field={field}
          text={text}
          placeholder={placeholder}
          seeks={seeks}
          except={task}
          onText={(now) => {
            setText(now);
            setRefused(null);
          }}
          onPick={(target) => keeps(taskReferencePut(task, step, { text: target }))}
        />
      )}
      {!said && !chosen && (
        <div className="flex flex-wrap gap-x-0.5 px-1">
          {COMMON.map((one) => (
            <Quick key={one} onClick={() => choose(one)}>
              {kindWord(one)}
            </Quick>
          ))}
          <Quick onClick={(event) => setKinds(under(event.currentTarget))}>
            {t("referMoreKinds")}…
          </Quick>
        </div>
      )}
      {(isRead || (chosen && !changing)) && (
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            aria-haspopup="menu"
            aria-label={`${t("referKinds")}: ${kindWord(kind)}`}
            onClick={(event) => setKinds(under(event.currentTarget))}
            className="flex shrink-0 items-center gap-1.5 rounded-md bg-accent-soft px-2 py-1.5 text-[12.5px]"
          >
            <Glyph name={kindFigure(kind)} className="h-[14px] w-[14px]" />
            {kindWord(kind)}
          </button>
          {names && (
            <input
              ref={only}
              value={title ?? ""}
              aria-label={t("referTitle")}
              placeholder={read?.title ?? t("referTitle")}
              onChange={(event) => setTitle(event.target.value)}
              className="min-w-0 flex-1 rounded-md bg-hover px-2.5 py-1.5 outline-none placeholder:text-faint"
            />
          )}
        </div>
      )}
      {chosen === "session" && !changing && !read?.agent && (
        <select
          value={agent}
          aria-label={t("referAgent")}
          onChange={(event) => setAgent(event.target.value)}
          className="rounded-md bg-hover px-2 py-1.5 text-[12.5px] outline-none"
        >
          {Object.entries(agents).map(([one, called]) => (
            <option key={one} value={one}>
              {called}
            </option>
          ))}
        </select>
      )}
      {why && (
        <p role="alert" className="px-1 text-[11.5px] leading-relaxed text-hue-amber">
          {why}
        </p>
      )}
      <div className="flex justify-end gap-1.5">
        <button
          type="button"
          onClick={onCancel}
          className="rounded-md px-2.5 py-1 text-[11.5px] text-faint hover:bg-hover"
        >
          {t("referCancel")}
        </button>
        {!seeks && (
          <button
            type="submit"
            disabled={!canSend || sending}
            className="rounded-md bg-accent-soft px-2.5 py-1 text-[11.5px] text-ink disabled:opacity-50"
          >
            {t(changing ? "referChangeSave" : "referSave")}
          </button>
        )}
      </div>
      {kinds && (
        <Menu
          at={kinds}
          label={t("referKinds")}
          choices={REF_KINDS.filter((one) => !OF_TISTY.includes(one)).map((one) => ({
            key: one,
            label: kindWord(one),
            glyph: kindFigure(one),
            on: Boolean(said || chosen) && one === kind,
            onPick: () => choose(one),
          }))}
          onClose={() => setKinds(null)}
        />
      )}
    </form>
  );
}

const under = (on: HTMLElement): Anchor => {
  const box = on.getBoundingClientRect();
  return { x: box.left, y: box.bottom + 4, top: box.top };
};

function Quick({
  onClick,
  children,
}: Readonly<{
  onClick: (event: React.MouseEvent<HTMLButtonElement>) => void;
  children: React.ReactNode;
}>) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="rounded-md px-1.5 py-1 text-[11.5px] text-faint hover:bg-hover hover:text-ink"
    >
      {children}
    </button>
  );
}

const leftOpen = () => {};

function Seeking({
  field,
  text,
  placeholder,
  seeks,
  except,
  onText,
  onPick,
}: Readonly<{
  field: React.RefObject<HTMLInputElement | null>;
  text: string;
  placeholder: string;
  seeks: boolean;
  except: string;
  onText: (text: string) => void;
  onPick: (target: string) => void;
}>) {
  const word = seeks ? text : "";
  const papers = useDocs(seeks);
  const tasks = useFoundTasks(word);
  const rows: Pickable[] = seeks
    ? [
        ...docsAsked(papers, word, FOUND).map((one) => ({
          key: one.id,
          figure: kindFigure("doc"),
          label: named(one),
          detail: kindWord("doc"),
          onPick: () => onPick(`tisty:doc/${one.file}`),
        })),
        ...(tasks ?? [])
          .filter((one: Task) => one.id !== except)
          .slice(0, FOUND)
          .map((one: Task) => ({
            key: one.id,
            figure: kindFigure("task"),
            label: one.title,
            detail: kindWord("task"),
            onPick: () => onPick(`tisty:task/${one.id}`),
          })),
      ]
    : [];
  const { on, setAt, keyed } = usePicker(rows, word, leftOpen);
  const list = useId();
  return (
    <>
      <input
        {...searchField}
        ref={field}
        value={text}
        role="combobox"
        aria-expanded={rows.length > 0}
        aria-controls={list}
        aria-activedescendant={optionOf(list, on)}
        aria-label={t("referField")}
        placeholder={placeholder}
        onChange={(event) => onText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key !== "Escape" && !event.nativeEvent.isComposing) keyed(event);
        }}
        className="w-full rounded-md bg-hover px-2.5 py-1.5 outline-none placeholder:text-faint"
      />
      {rows.length > 0 && (
        <div className="scroller max-h-[220px]">
          <PickList id={list} label={t("referField")} rows={rows} on={on} onHover={setAt} />
        </div>
      )}
      {seeks && rows.length === 0 && tasks !== null && (
        <p className="px-1 text-[11.5px] leading-relaxed text-faint">{t("referNoneFound")}</p>
      )}
    </>
  );
}
