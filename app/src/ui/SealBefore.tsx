import { rekeyRoom, type SealShown, sealingRoom } from "../core";
import { PHONE_JOINING } from "../featureFlags";
import { numbered } from "../format";
import { fill, t } from "../locales";
import { mild } from "./Rows";
import { BeforeTurn, BehindCheck, Check, RoomCheck, useRoom } from "./SealChecks";

interface Props {
  shown: SealShown;
  provider: string;
  onCreate: () => void;
  onConfirm: () => void;
  onClose: () => void;
  onGo: () => void;
}

const phraseReady = (shown: SealShown): boolean => shown.held && shown.confirmed;

function PhraseCheck({
  shown,
  onCreate,
  onConfirm,
}: Readonly<Pick<Props, "shown" | "onCreate" | "onConfirm">>) {
  if (phraseReady(shown)) return <Check ok>{t("sealPhraseOk")}</Check>;
  if (shown.phraseElsewhere) return <Check ok={false}>{t("sealPhraseAway")}</Check>;
  return (
    <Check
      ok={false}
      act={
        <button type="button" className={mild} onClick={shown.held ? onConfirm : onCreate}>
          {t(shown.held ? "sealPhraseConfirm" : "sealPhraseCreate")}
        </button>
      }
    >
      {t(shown.held ? "sealPhraseUnconfirmed" : "sealPhraseMissing")}
    </Check>
  );
}

export function BeforeSealing({
  shown,
  provider,
  onCreate,
  onConfirm,
  onClose,
  onGo,
}: Readonly<Props>) {
  const { room, roomy } = useRoom(sealingRoom);
  return (
    <BeforeTurn
      title={t("sealTitle")}
      lead={fill("sealWhat", provider)}
      checks={
        <>
          <PhraseCheck shown={shown} onCreate={onCreate} onConfirm={onConfirm} />
          <RoomCheck room={room} roomy={roomy} provider={provider} />
          <BehindCheck behind={shown.behind} />
        </>
      }
      know={
        <p className="mt-1 text-[12.5px] leading-relaxed text-soft">
          {fill("sealKnowWhat", provider)}
        </p>
      }
      go={t("sealGo")}
      ready={phraseReady(shown) && shown.behind.length === 0 && roomy}
      onClose={onClose}
      onGo={onGo}
    />
  );
}

export function BeforeRekeying({
  shown,
  provider,
  onCreate,
  onConfirm,
  onClose,
  onGo,
}: Readonly<Props>) {
  const { room, roomy } = useRoom(rekeyRoom);
  const kept = shown.plainKept ?? 0;
  const plainDone = !shown.plainLeft || kept > 0;
  const behind = shown.rekey ?? [];
  return (
    <BeforeTurn
      title={t("rekeyTitle")}
      lead={fill("rekeyWhy", provider)}
      checks={
        <>
          <PhraseCheck shown={shown} onCreate={onCreate} onConfirm={onConfirm} />
          {!plainDone && (
            <Check ok={false} why={t("rekeyPlainFirstWhy")}>
              {fill("rekeyPlainFirst", provider)}
            </Check>
          )}
          <RoomCheck room={room} roomy={roomy} provider={provider} />
          <BehindCheck behind={behind} />
        </>
      }
      know={
        <ul className="mt-1 flex list-disc flex-col gap-1 pl-5 text-[12.5px] leading-relaxed text-soft">
          {kept > 0 && (
            <li className="font-medium text-ink">
              {fill("rekeyKnowPlain", provider, numbered(kept))}
            </li>
          )}
          <li>{t("rekeyKnowPhrase")}</li>
          <li>{fill("rekeyKnowKept", provider)}</li>
          <li>{t("rekeyKnowRoom")}</li>
          <li>{t("rekeyKnowOthers")}</li>
          {PHONE_JOINING && <li>{t("rekeyKnowPhone")}</li>}
          <li>{t("rekeyKnowOff")}</li>
        </ul>
      }
      go={t("rekeyGo")}
      ready={phraseReady(shown) && plainDone && behind.length === 0 && roomy}
      onClose={onClose}
      onGo={onGo}
    />
  );
}
