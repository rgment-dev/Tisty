import { t } from "../locales";

const FACTS = ["w-24", "w-32", "w-20", "w-28"];
const WORDS = ["w-2/5", "w-11/12", "w-4/5", "w-3/5"];

/** The shape of a card and its words, in their place until both can be seen at once. */
export function CardComing() {
  return (
    <div role="status" className="card-coming">
      <span className="sr-only">{t("viewOpening")}</span>
      <div aria-hidden="true" className="card-frame h-[70vh] rounded-[10px] border-b">
        {/* An element that pulses has its opacity taken, so what fades it in stands around it. */}
        <div className="card-lines">
          <div className="flex flex-col gap-3 pt-3 motion-safe:animate-pulse">
            <span className="h-5 w-16 rounded-full bg-hover" />
            <span className="h-5 w-48 rounded-md bg-hover" />
            <div className="rounded-[10px] bg-desk px-3.5 py-1">
              {FACTS.map((wide) => (
                <div
                  key={wide}
                  className="flex justify-between border-b border-hair py-2.5 last:border-b-0"
                >
                  <span className="h-2.5 w-16 rounded-full bg-hover" />
                  <span className={`h-2.5 rounded-full bg-hover ${wide}`} />
                </div>
              ))}
            </div>
            {WORDS.map((wide) => (
              <span key={wide} className={`h-2.5 rounded-full bg-hover ${wide}`} />
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

/** Said where the card would stand, over words that no longer wait for it. */
export function CardLate() {
  return (
    <div className="lent-above">
      <p role="status" className="pt-3 text-[12.5px] text-soft">
        {t("cardLate")}
      </p>
    </div>
  );
}
