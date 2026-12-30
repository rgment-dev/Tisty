import { open } from "@tauri-apps/plugin-dialog";
import { type FormEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import {
  type Field,
  type Limits,
  type Said,
  type TalkAgent,
  TalkAgentRefused,
  type Tried,
  talkAgentKeep,
  talkAgentRemove,
  talkAgentTry,
  type Works,
} from "../api/talkAgents";
import { fill, t, type Word } from "../locales";
import { saidPlainly } from "../refusal";
import { useCareful } from "./Careful";
import type { Danger } from "./dangers";
import { Note } from "./RowNotes";
import { mild, risky, strong } from "./Rows";

export interface Talker {
  id: string;
  name: string;
}

interface Props {
  agent?: TalkAgent;
  talkers: Talker[];
  onClose: () => void;
  onKept: () => void;
}

const NEW: Said = {
  name: "",
  command: "",
  args: [],
  works: "apart",
  limits: { rests: 30, answers: 10, alone: 20 },
  plugins: [],
  on: true,
};

const field =
  "rounded-md border border-line bg-transparent px-2.5 py-1.5 text-[13px] text-ink placeholder:text-faint focus:border-accent focus:outline-none disabled:opacity-60 aria-invalid:border-urgent";

type Where = "apart" | "in" | "asks";
const WHERE: readonly [Where, Word][] = [
  ["apart", "talkAgentApart"],
  ["in", "talkAgentIn"],
  ["asks", "talkAgentAsksWhere"],
];
const whereOf = (works: Works): Where => (typeof works === "string" ? works : "in");

const LIMITS = [
  ["rests", "talkAgentRests", 1, 1440],
  ["answers", "talkAgentAnswers", 1, 240],
  ["alone", "talkAgentAlone", 0, 1000],
] as const;

const fits = (limits: Limits): boolean =>
  LIMITS.every(([one, , least, most]) => {
    const said = limits[one];
    return Number.isInteger(said) && said >= least && said <= most;
  });

const REMOVING = (name: string): Danger => ({
  title: fill("talkAgentRemoveNamed", name),
  lead: t("talkAgentRemoveLead"),
  points: [t("talkAgentRemoveOne"), t("talkAgentRemoveTwo")],
  go: t("remove"),
});

interface Trouble {
  field?: Field;
  text: string;
}

const troubleOf = (problem: unknown): Trouble => ({
  field: problem instanceof TalkAgentRefused ? problem.field : undefined,
  text: saidPlainly(problem),
});

function Part({ label, children }: { label: string; children: ReactNode }) {
  return (
    <fieldset className="mt-4">
      <legend className="mb-1.5 text-[12.5px] font-semibold">{label}</legend>
      {children}
    </fieldset>
  );
}

export default function AgentsProtocolForm({ agent, talkers, onClose, onKept }: Props) {
  const [said, setSaid] = useState<Said>(() => (agent ? saidOf(agent) : NEW));
  const [lines, setLines] = useState(() => said.args.join("\n"));
  const [folder, setFolder] = useState(() => (typeof said.works === "string" ? "" : said.works.in));
  const [doing, setDoing] = useState<"trying" | "keeping">();
  const [tried, setTried] = useState<Tried>();
  const [trouble, setTrouble] = useState<Trouble>();
  const turn = useRef(0);
  const id = useId();
  const form = useRef<HTMLFormElement>(null);
  // What is wrong is written beside its field, which may be out of view from the buttons.
  useEffect(() => {
    if (trouble?.field) form.current?.querySelector<HTMLElement>("[data-wrong]")?.focus();
  }, [trouble]);
  // One that has the leave is here to be taken off, though it asks for nothing by now.
  const others = (agent?.plugins ?? []).filter((one) => !talkers.some(({ id }) => id === one));
  const all = [...talkers, ...others.map((one) => ({ id: one, name: one }))];

  const now = (): Said => ({
    ...said,
    args: lines.split("\n").filter((one) => one.trim() !== ""),
  });
  const put = (part: Partial<Said>) => setSaid((was) => ({ ...was, ...part }));
  // What was seen was of the command as it was, so another one is of nobody yet.
  const another = () => {
    turn.current += 1;
    setTried(undefined);
    setTrouble(undefined);
    setDoing((was) => (was === "trying" ? undefined : was));
  };

  const limitsFit = () => {
    if (fits(said.limits)) return true;
    setTrouble(troubleOf(TalkAgentRefused.at("limits")));
    return false;
  };
  const attempt = async () => {
    another();
    if (!limitsFit()) return;
    const mine = turn.current;
    setDoing("trying");
    try {
      const seen = await talkAgentTry(now());
      if (mine === turn.current) setTried(seen);
    } catch (e) {
      if (mine === turn.current) setTrouble(troubleOf(e));
    } finally {
      if (mine === turn.current) setDoing(undefined);
    }
  };
  const keep = async (event: FormEvent) => {
    event.preventDefault();
    if (doing || !limitsFit()) return;
    setTrouble(undefined);
    setDoing("keeping");
    try {
      await talkAgentKeep(agent?.id ?? null, now());
      onKept();
    } catch (e) {
      setTrouble(troubleOf(e));
      setDoing(undefined);
    }
  };
  const careful = useCareful();
  const remove = async (one: TalkAgent) => {
    if (!(await careful.ask(REMOVING(one.name)))) return;
    another();
    setDoing("keeping");
    try {
      await talkAgentRemove(one.id);
      onKept();
    } catch (e) {
      setTrouble(troubleOf(e));
      setDoing(undefined);
    }
  };
  const choose = async () => {
    const at = await open({ directory: true });
    if (typeof at !== "string") return;
    setFolder(at);
    put({ works: { in: at } });
  };
  const invalid = (one: Field) =>
    trouble?.field === one ? { "aria-invalid": true, "data-wrong": "" } : {};
  const wrong = (one: Field) =>
    trouble?.field === one && (
      <span role="alert" className="mt-1 block text-[11.5px] text-urgent">
        {trouble.text}
      </span>
    );
  const where = whereOf(said.works);

  return (
    <form
      ref={form}
      noValidate
      onSubmit={(event) => void keep(event)}
      aria-labelledby={`${id}-title`}
      className="mb-3 rounded-[10px] border border-hair px-4 py-3.5"
    >
      <h3 id={`${id}-title`} className="mb-3 text-[13px] font-semibold">
        {agent ? fill("talkAgentEditNamed", agent.name) : t("talkAgentAdd")}
      </h3>
      <label className="block text-[12.5px] font-semibold">
        <span className="mb-1 block">{t("talkAgentName")}</span>
        <input
          value={said.name}
          maxLength={60}
          onChange={(e) => put({ name: e.target.value })}
          className={`${field} w-full font-normal`}
          {...invalid("name")}
        />
      </label>
      {wrong("name")}
      <label className="mt-3 block text-[12.5px] font-semibold">
        <span className="mb-1 block">{t("talkAgentCommand")}</span>
        <input
          value={said.command}
          spellCheck={false}
          autoCapitalize="off"
          aria-describedby={`${id}-command`}
          onChange={(e) => {
            another();
            put({ command: e.target.value });
          }}
          className={`${field} w-full font-mono font-normal`}
          {...invalid("command")}
        />
      </label>
      {wrong("command")}
      <p id={`${id}-command`} className="mt-1 text-[11.5px] text-faint">
        {t("talkAgentCommandWhy")}
      </p>
      <label className="mt-3 block text-[12.5px] font-semibold">
        <span className="mb-1 block">{t("talkAgentArgs")}</span>
        <textarea
          value={lines}
          rows={3}
          spellCheck={false}
          aria-describedby={`${id}-args`}
          onChange={(e) => {
            another();
            setLines(e.target.value);
          }}
          className={`${field} w-full resize-y font-mono font-normal`}
          {...invalid("args")}
        />
      </label>
      {wrong("args")}
      <p id={`${id}-args`} className="mt-1 text-[11.5px] text-faint">
        {t("talkAgentArgsWhy")}
      </p>

      <Part label={t("talkAgentFolder")}>
        {WHERE.map(([one, word]) => (
          <div key={one}>
            <label className="flex items-center gap-2 py-0.5 text-[12.5px]">
              <input
                type="radio"
                name={`${id}-where`}
                checked={where === one}
                onChange={() => put({ works: one === "in" ? { in: folder } : one })}
                className="size-[13px] accent-accent"
              />
              {t(word)}
            </label>
            {one === "in" && where === "in" && (
              <div className="my-1 flex items-center gap-2.5 pl-[21px]">
                <button
                  type="button"
                  data-wrong={trouble?.field === "works" ? "" : undefined}
                  onClick={() => void choose()}
                  className={mild}
                >
                  {t("talkAgentChoose")}
                </button>
                <span className="min-w-0 flex-1 truncate font-mono text-[11.5px] text-soft">
                  {folder}
                </span>
              </div>
            )}
          </div>
        ))}
        {wrong("works")}
      </Part>

      <Part label={t("talkAgentLimits")}>
        {LIMITS.map(([one, word, least, most]) => (
          <label key={one} className="flex items-center gap-3 py-1 text-[12.5px]">
            <span className="min-w-0 flex-1">{t(word)}</span>
            <input
              type="number"
              min={least}
              max={most}
              value={Number.isNaN(said.limits[one]) ? "" : said.limits[one]}
              onChange={(e) =>
                put({ limits: { ...said.limits, [one]: Number.parseInt(e.target.value, 10) } })
              }
              className={`${field} w-20 shrink-0 text-right`}
              {...invalid("limits")}
            />
          </label>
        ))}
        {wrong("limits")}
      </Part>

      <Part label={t("talkAgentPlugins")}>
        {all.length === 0 && (
          <p className="text-[12.5px] text-faint">{t("talkAgentPluginsNone")}</p>
        )}
        {all.map(({ id: plugin, name }) => (
          <label key={plugin} className="flex items-center gap-2 py-0.5 text-[12.5px]">
            <input
              type="checkbox"
              checked={said.plugins.includes(plugin)}
              onChange={(e) => {
                const others = said.plugins.filter((one) => one !== plugin);
                put({ plugins: e.target.checked ? [...others, plugin] : others });
              }}
              className="size-[13px] accent-accent"
            />
            {name}
          </label>
        ))}
      </Part>

      <Note kind="warn">{t("talkAgentWarning")}</Note>
      <div aria-live="polite">
        {doing === "trying" && (
          <p className="mt-2 text-[12.5px] text-soft">{t("talkAgentTrying")}</p>
        )}
        {tried && <Seen tried={tried} />}
        {trouble && !trouble.field && <Note kind="err">{trouble.text}</Note>}
      </div>
      <div className="mt-4 flex items-center gap-2">
        <button
          type="button"
          disabled={doing !== undefined}
          onClick={() => void attempt()}
          className={mild}
        >
          {t("talkAgentTry")}
        </button>
        <span className="flex-1" />
        <button type="button" onClick={onClose} className={mild}>
          {t("cancel")}
        </button>
        <button type="submit" disabled={doing !== undefined} className={strong}>
          {t("saveIt")}
        </button>
      </div>
      {agent && (
        <div className="mt-4 border-t border-hair pt-3">
          {careful.shown}
          <button
            type="button"
            disabled={doing === "keeping"}
            onClick={() => void remove(agent)}
            className={risky}
          >
            {t("talkAgentRemove")}
          </button>
        </div>
      )}
    </form>
  );
}

const saidOf = ({ name, command, args, works, limits, plugins, on }: TalkAgent): Said => ({
  name,
  command,
  args,
  works,
  limits,
  plugins,
  on,
});

function Seen({ tried }: { tried: Tried }) {
  if (tried.word === "not-started") return <Note kind="err">{t("talkAgentSaidNothing")}</Note>;
  const words = [
    tried.word === "signed-out" && t("pluginTalkSignedOut"),
    t(tried.asks ? "talkAgentAsks" : "talkAgentAsksNot"),
    tried.images && t("talkAgentImages"),
    tried.resumes && t("talkAgentResumes"),
  ].filter((one) => one !== false);
  return (
    <div className="mt-2 rounded-[10px] border border-hair px-3 py-2 text-[12.5px] leading-snug">
      <p className="font-semibold">
        {tried.name ? fill("talkAgentAnswered", tried.name) : t("talkAgentAnsweredNameless")}
      </p>
      <ul className="mt-1 text-soft">
        {words.map((one) => (
          <li key={one}>{one}</li>
        ))}
      </ul>
    </div>
  );
}
