import { useCallback, useEffect, useState } from "react";
import { AGENTS_CHANGED } from "../agentsSync";
import { agentsLeadOut, agentsLeads, type LedLine } from "../api/agentLeads";
import { t } from "../locales";
import { saidPlainly } from "../refusal";
import type { Word } from "./Card";
import PathSaid from "./PathSaid";
import { Line, mild } from "./Rows";

/** The lines Tisty put in Gemini's own file, each with a way to take it out. */
export default function GeminiLines({
  held,
  fail,
}: Readonly<{ held: boolean; fail: (word?: Word) => void }>) {
  const [all, setAll] = useState<readonly LedLine[]>([]);
  const [busy, setBusy] = useState(false);

  const look = useCallback(() => {
    void agentsLeads()
      .then(setAll)
      .catch(() => undefined);
  }, []);
  useEffect(() => {
    look();
    window.addEventListener(AGENTS_CHANGED, look);
    return () => window.removeEventListener(AGENTS_CHANGED, look);
  }, [look]);

  const out = (line: string) => {
    setBusy(true);
    fail();
    void agentsLeadOut(line)
      .then((left) => {
        setAll(left);
        window.dispatchEvent(new Event(AGENTS_CHANGED));
      })
      .catch((e: unknown) => fail({ card: "wiring", text: saidPlainly(e) }))
      .finally(() => setBusy(false));
  };

  const [first] = all;
  if (!first) return null;
  return (
    <section aria-labelledby="gemini-lines" className="mt-4">
      <span
        id="gemini-lines"
        className="block text-[11.5px] font-semibold tracking-[0.06em] text-faint uppercase"
      >
        {t("geminiLines")}
      </span>
      <p className="mt-1.5 text-[12.5px] leading-relaxed text-soft">
        {t("geminiLinesWhere")} <PathSaid at={first.at} />
      </p>
      <div className="mt-1.5 rounded-[10px] border border-hair px-3 py-1.5">
        {all.map(({ line, gone }) => (
          <Line
            key={line}
            item
            title={<PathSaid at={line} />}
            why={t(gone ? "geminiLineGone" : "geminiLineWhy")}
            which="wiring"
          >
            <button
              type="button"
              aria-label={`${t("remove")} ${line}`}
              disabled={held || busy}
              onClick={() => out(line)}
              className={mild}
            >
              {t("remove")}
            </button>
          </Line>
        ))}
      </div>
    </section>
  );
}
