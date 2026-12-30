import { type ReactNode, useId, useState } from "react";
import { talkAgentFolder } from "../api/talkAgents";
import type { TalkAbout, TalkChoice } from "../api/talkOpening";
import { fill, t, type Word } from "../locales";
import type { TalkAsked } from "../plugins/asking";
import { type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { mild, strong } from "./Rows";
import { plainToSee } from "./unseen";

const ABOUT: Record<TalkAbout["kind"], Word> = {
  doc: "talkOpenDoc",
  task: "talkOpenTask",
  folder: "talkOpenFolder",
};

function Agent({ one }: { one: TalkChoice }) {
  return (
    <span className="block min-w-0 text-[11.5px] leading-relaxed text-soft">
      <span className="block text-[13px] font-semibold text-ink">{plainToSee(one.name)}</span>
      <PathSaid at={one.program} />
      {one.args.map((arg, nth) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: the same one may be told twice, and none moves
        <span key={nth} className="ml-[1ch] font-mono [overflow-wrap:anywhere]">
          {plainToSee(arg)}
        </span>
      ))}
    </span>
  );
}

function Row({ label, children }: { label: Word; children: ReactNode }) {
  return (
    <div className="gap-3 sm:flex sm:items-baseline">
      <dt className="shrink-0 text-soft sm:w-20">{t(label)}</dt>
      <dd className="min-w-0 flex-1 space-y-1 text-ink [overflow-wrap:anywhere]">{children}</dd>
    </div>
  );
}

function Where({
  one,
  folder,
  busy,
  onChoose,
}: {
  one: TalkChoice;
  folder: string | null;
  busy: boolean;
  onChoose: () => void;
}) {
  if (one.works === "apart") return <p>{t("talkOpenApart")}</p>;
  if (one.works !== "asks") return <PathSaid at={one.works.in} />;
  return (
    <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1">
      {folder && <PathSaid at={folder} />}
      <button type="button" className={mild} disabled={busy} onClick={onChoose}>
        {t(folder ? "talkOpenOther" : "talkAgentChoose")}
      </button>
    </div>
  );
}

/** Where the person reads which agent of theirs would open, where it works and what the plugin gets, before it does. */
export default function TalkAsking({ asked, question }: Asking<TalkAsked>) {
  const { ready, busy, trouble, spent, no, yes } = useAnswer(question);
  const { shown, plugin } = asked;
  const name = useId();
  const [picked, setPicked] = useState(shown.agents[0]?.agent);
  const [folder, setFolder] = useState<string | null>(null);
  const [choosing, setChoosing] = useState(false);
  const one = shown.agents.find(({ agent }) => agent === picked);
  if (!one) return null;
  const still = busy || choosing || spent;
  const lacks = one.works === "asks" && folder === null;
  const choose = async () => {
    setChoosing(true);
    try {
      const at = await talkAgentFolder();
      if (at !== null) setFolder(at);
    } finally {
      setChoosing(false);
    }
  };
  return (
    <Modal
      title={fill(shown.again ? "talkOpenAgain" : "talkOpenTitle", plugin)}
      wide
      uncalled
      onClose={no}
    >
      <fieldset className="rounded-[10px] border border-hair px-3 py-2">
        <legend className="sr-only">{t("talkOpenWhich")}</legend>
        {shown.agents.length === 1 ? (
          <Agent one={one} />
        ) : (
          shown.agents.map((each) => (
            <label key={each.agent} className="flex items-start gap-2 py-1">
              <input
                type="radio"
                name={name}
                checked={each.agent === picked}
                disabled={still}
                onChange={() => setPicked(each.agent)}
                className="mt-[3px] size-[13px] shrink-0 accent-accent"
              />
              <Agent one={each} />
            </label>
          ))
        )}
      </fieldset>
      <dl className="mt-4 space-y-2.5 text-[12.5px] leading-relaxed">
        {shown.about && (
          <Row label="talkOpenAbout">
            {fill(ABOUT[shown.about.kind], plainToSee(shown.about.title))}
          </Row>
        )}
        <Row label="talkOpenPlace">
          <Where one={one} folder={folder} busy={still} onChoose={() => void choose()} />
        </Row>
        <Row label="talkOpenLeave">
          <p>{t("talkOpenReach")}</p>
          <p>{t(one.asks ? "talkOpenAsks" : "talkAgentAsksNot")}</p>
        </Row>
        <Row label="talkOpenPrivacy">
          <p>{fill(shown.again ? "talkOpenHearsAll" : "talkOpenHears", plugin)}</p>
          <p>{t("talkOpenProvider")}</p>
          <p>{t("talkOpenNothingYet")}</p>
        </Row>
      </dl>
      <div aria-live="polite">
        {busy && <p className="mt-3 text-[12.5px] text-soft">{t("talkOpening")}</p>}
      </div>
      <Trouble said={trouble} />
      <div className="mt-5 flex justify-end gap-2">
        <button type="button" className={spent ? strong : mild} disabled={busy} onClick={no}>
          {t(spent ? "close" : "pluginTargetsNo")}
        </button>
        {!spent && (
          <button
            type="button"
            className={strong}
            disabled={!ready || choosing || lacks}
            onClick={() => yes(folder && one.works === "asks" ? [one.agent, folder] : [one.agent])}
          >
            {t(shown.again ? "talkOpenGoOn" : "talkOpenYes")}
          </button>
        )}
      </div>
    </Modal>
  );
}
