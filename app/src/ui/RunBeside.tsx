import type { RunWorks } from "../api/plugins";
import { weigh } from "../format";
import { locale, perCount, t } from "../locales";
import PathSaid from "./PathSaid";
import { plainToSee } from "./unseen";

/** The rows of a list of facts that say where it runs. */
export function RunsIn({ at, leads, distro, user }: RunWorks) {
  return (
    <>
      {at && (
        <>
          <dt className="text-faint">{t("pluginScriptWhere")}</dt>
          <dd className="text-ink">
            <PathSaid at={at} />
            {leads && (
              <span className="block">
                {t("pluginPlacesLeads")} <PathSaid at={leads} />
              </span>
            )}
          </dd>
        </>
      )}
      {distro && (
        <>
          <dt className="text-faint">{t("pluginScriptDistro")}</dt>
          <dd className="text-ink">{plainToSee(distro)}</dd>
        </>
      )}
      {user && (
        <>
          <dt className="text-faint">{t("pluginScriptUser")}</dt>
          <dd className="text-ink">{plainToSee(user)}</dd>
        </>
      )}
    </>
  );
}

export function RunTells({ user, output, vars }: RunWorks) {
  const given = Object.entries(vars ?? {});
  return (
    <>
      {given.length > 0 && (
        <div className="mt-2 text-[12.5px] text-soft">
          <p>{t("pluginRunVars")}</p>
          {given.map(([name, said]) => (
            <pre
              key={name}
              className="mt-1 whitespace-pre-wrap font-mono text-[12.5px] leading-relaxed text-ink [overflow-wrap:anywhere]"
            >
              {plainToSee(`${name}=${said}`)}
            </pre>
          ))}
        </div>
      )}
      {output && <p className="mt-2 text-[12.5px] text-ink">{t("pluginRunOutput")}</p>}
      {user === "root" && (
        <p className="mt-2 text-[12.5px] text-hue-amber">{t("pluginScriptRoot")}</p>
      )}
    </>
  );
}

// A tab and the end of a line are seen as what they are, whichever system wrote them.
const spelled = (text: string) =>
  text
    .split(/(\t|\r?\n)/)
    .map((one, n) => (n % 2 === 0 ? plainToSee(one) : one))
    .join("");

const linesOf = (text: string) => text.replace(/\n$/, "").split("\n").length;

/** What the script is sent: folded, but for one with something in it that would not be seen. */
export function RunInput({ text, secret }: Readonly<{ text: string; secret: boolean }>) {
  const shown = spelled(text);
  const hides = shown !== text;
  const lines = linesOf(text);
  const size = perCount("pluginSendLines", lines, { count: lines.toLocaleString(locale()) });
  return (
    <>
      {secret && <p className="mt-3 text-[12.5px] text-hue-amber">{t("pluginRunInputSecret")}</p>}
      {hides && <p className="mt-3 text-[12.5px] text-hue-amber">{t("pluginRunInputHides")}</p>}
      <details open={hides} className="mt-3 rounded-[10px] border border-hair text-[12.5px]">
        <summary className="cursor-pointer px-3 py-2 leading-relaxed text-ink">
          {[t("pluginRunInput"), size, weigh(new Blob([text]).size)].join(" · ")}
        </summary>
        <p className="border-t border-hair px-3 pt-2 text-soft">{t("pluginRunInputWhy")}</p>
        <section
          aria-label={t("pluginRunInput")}
          // biome-ignore lint/a11y/noNoninteractiveTabindex: the keys scroll it, so Tab has to reach it
          tabIndex={0}
          className="max-h-[30vh] overflow-auto px-3 py-2"
        >
          <pre className="whitespace-pre-wrap font-mono text-[12.5px] leading-relaxed text-ink [overflow-wrap:anywhere]">
            {shown}
          </pre>
        </section>
      </details>
    </>
  );
}
