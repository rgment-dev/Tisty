import type { SealTold, SealTurn } from "../core";
import { fill, perCount, t } from "../locales";
import { plainly } from "../refusal";
import { causeSaid, waitSaid } from "../syncSaid";
import { useMinute } from "../today";
import { mild, strong } from "./Rows";
import SealMissing from "./SealMissing";

const AT: Record<SealTold["step"], number> = {
  claimed: 0,
  copying: 0,
  closed: 1,
  settling: 1,
  wiping: 3,
  done: 4,
};

const SAID = {
  on: { title: "sealTurningOn", last: "sealStepSwitchOn" },
  off: { title: "sealTurningOff", last: "sealStepSwitchOff" },
  rekey: { title: "rekeyTurning", last: "rekeyStepSwitch" },
} as const satisfies Record<SealTurn, unknown>;

const waitingSaid = (on: NonNullable<SealTold["waiting"]>, provider: string, now: Date): string => {
  if (on === "local") return t("sealWaitLocal");
  if (on === "busy") return t("deferredBusy");
  if (on === "budget") return waitSaid("deferredBudget", now);
  if (on === "paused") return t("deferredPaused");
  if (on === "cloud") return fill("sealWaitCloud", provider);
  if (on === "offline") return fill("sealWaitOffline", provider);
  return causeSaid(on, provider) ?? fill("sealWaitOffline", provider);
};

const stoppedSaid = ({ why, about, missing }: SealTold): string => {
  if (!why) return t("sealStopped");
  if (missing?.length) return perCount("sealMissing", missing.length);
  return plainly({ code: why, name: about ?? undefined });
};

export default function SealProgress({
  told,
  provider,
  onCancel,
  onAgain,
}: Readonly<{
  told: SealTold;
  provider: string;
  onCancel: () => void;
  onAgain: () => void;
}>) {
  const minute = useMinute();
  const at = AT[told.step];
  const going = !told.stopped && !told.waiting;
  const switched = told.step === "wiping";

  const intact = told.turn === "rekey" ? "rekeyIntact" : "sealIntact";
  const footSaid = switched ? "rekeySwitched" : intact;

  const copied = () => {
    if (told.step === "copying" && told.done + told.left > 0)
      return fill("sealStepCopied", String(told.done), String(told.left));
    return at === 0 && going ? t("sealStepCounting") : undefined;
  };
  const settled = () => {
    if (at > 1) return undefined;
    if (told.step === "settling" && told.left > 0)
      return fill("sealStepSettlingLeft", String(told.left));
    return t(at === 1 && going ? "sealStepSettling" : "sealStepCloseWhy");
  };
  const wiped =
    told.step === "wiping" && told.done + told.left > 0
      ? fill("rekeyStepWiped", String(told.done), String(told.left))
      : undefined;

  const step = (index: number, label: string, detail?: string) => (
    <li className="flex gap-2">
      <span
        aria-hidden="true"
        className={`w-4 shrink-0 ${index < at ? "text-hue-teal" : "text-faint"} ${index === at && !told.stopped ? "motion-safe:animate-pulse" : ""}`}
      >
        {index < at ? "✓" : index === at ? "…" : "·"}
      </span>
      <span className="min-w-0 flex-1">
        <span className="block">{label}</span>
        {detail && <span className="block text-soft">{detail}</span>}
      </span>
    </li>
  );
  return (
    <>
      <p className="text-[13px] font-semibold">{t(SAID[told.turn].title)}</p>
      <p className="mt-0.5 text-[12.5px] leading-relaxed text-soft">{t("sealKeepWorking")}</p>
      <ul className="mt-3 flex flex-col gap-2 text-[12.5px]">
        {step(0, t("sealStepCopy"), copied())}
        {step(1, t("sealStepClose"), settled())}
        {step(2, t(SAID[told.turn].last))}
        {told.turn === "rekey" && step(3, t("rekeyWipe"), wiped)}
      </ul>
      {told.refused > 0 && (
        <p className="mt-2 text-[12.5px] text-soft">{fill("sealRefused", String(told.refused))}</p>
      )}
      {Boolean(told.damaged) && (
        <p className="mt-2 text-[12.5px] text-soft">
          {perCount("sealDamagedSoFar", told.damaged ?? 0)}
        </p>
      )}
      {told.waiting && !told.stopped && (
        <p role="status" className="mt-2 text-[12.5px] text-soft">
          {waitingSaid(told.waiting, provider, minute)}
        </p>
      )}
      {told.stopped && (
        <p role="alert" className="mt-2 text-[12.5px] text-urgent">
          {stoppedSaid(told)}
        </p>
      )}
      {told.stopped && told.missing && told.missing.length > 0 && (
        <SealMissing missing={told.missing} unread={Boolean(told.unread)} closed={at > 0} />
      )}
      <p className="mt-3 text-[11.5px] text-faint">{t(footSaid)}</p>
      <div className="mt-3 flex flex-wrap justify-end gap-2 empty:hidden">
        {!switched && (
          <button type="button" className={mild} onClick={onCancel}>
            {t("cancel")}
          </button>
        )}
        {told.stopped && (
          <button type="button" className={strong} onClick={onAgain}>
            {t("tryAgain")}
          </button>
        )}
      </div>
    </>
  );
}
