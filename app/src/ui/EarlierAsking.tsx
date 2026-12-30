import type { EarlierShown } from "../api/pluginEarlier";
import { fill, t } from "../locales";
import type { EarlierAsked } from "../plugins/asking";
import { Answers, type Asking, LeftUndone, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { plainToSee } from "./unseen";

interface Place {
  readonly at: string;
  readonly texts: readonly string[];
}

function Files({ said, all }: Readonly<{ said: string; all: readonly Place[] }>) {
  if (all.length === 0) return null;
  return (
    <div className="mt-1.5">
      <p>{said}</p>
      <ul>
        {all.map(({ at, texts }) => (
          <li key={at}>
            <p className="text-ink">
              <PathSaid at={at} />
            </p>
            {[...new Set(texts)].map((text) => (
              <pre
                key={text}
                className="mt-0.5 max-h-40 overflow-auto whitespace-pre-wrap font-mono text-[11.5px] leading-relaxed [overflow-wrap:anywhere]"
              >
                {text.split("\n").map(plainToSee).join("\n")}
              </pre>
            ))}
          </li>
        ))}
      </ul>
    </div>
  );
}

function One({ one, replaced }: Readonly<{ one: EarlierShown; replaced: boolean }>) {
  const { name, distro, gone, programs, files, returns, unread } = one;
  return (
    <li className="px-3 py-2.5 text-[12.5px] leading-relaxed text-soft">
      <p className="font-medium text-ink">
        <PathSaid at={name} />
      </p>
      <p>{fill("pluginEarlierRuns", programs.map(plainToSee).join(", "))}</p>
      {distro && (
        <p>{fill(gone ? "pluginEarlierDistroGone" : "pluginEarlierDistro", plainToSee(distro))}</p>
      )}
      {!replaced && (
        <Files
          said={t("pluginEarlierFiles")}
          all={files.map(({ at, commands }) => ({ at, texts: commands }))}
        />
      )}
      {unread && <p className="text-hue-amber">{t("pluginEarlierUnread")}</p>}
      <Files
        said={t("pluginEarlierReturns")}
        all={[...new Set(returns.map(({ at }) => at))].map((at) => ({
          at,
          texts: returns.filter((one) => one.at === at).map(({ raw }) => raw),
        }))}
      />
    </li>
  );
}

/** Whether scripts approved before 1.1 go, and what goes or comes back with each. */
export default function EarlierAsking({ asked, question }: Asking<EarlierAsked>) {
  const answer = useAnswer(question);
  const { scripts, plugin, replaced } = asked;
  if (answer.left)
    return <LeftUndone places={answer.left} why={t("pluginEarlierLeft")} onClose={answer.no} />;
  return (
    <Modal
      title={
        scripts.length === 1
          ? fill("pluginEarlierTitleOne", plugin)
          : fill("pluginEarlierTitle", plugin, String(scripts.length))
      }
      wide
      uncalled
      onClose={answer.no}
    >
      <section
        aria-label={t("pluginEarlierList")}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the keys scroll the list, so Tab has to reach it
        tabIndex={0}
        className="max-h-[65vh] overflow-auto"
      >
        <p className="text-[12.5px] leading-relaxed text-soft">
          {t(replaced ? "pluginEarlierReplaced" : "pluginEarlierGoes")}
        </p>
        <p className="mt-2 text-[12.5px] leading-relaxed text-soft">{t("pluginEarlierWhose")}</p>
        <ul className="mt-3 divide-y divide-hair rounded-[10px] border border-hair">
          {scripts.map((one) => (
            <One key={one.earlier} one={one} replaced={replaced} />
          ))}
        </ul>
      </section>
      <Trouble said={answer.trouble} />
      <Answers answer={answer} yes={t("pluginEarlierYes")} no="pluginEarlierNo" />
    </Modal>
  );
}
