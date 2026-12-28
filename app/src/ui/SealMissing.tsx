import type { DamagedFile } from "../core";
import { t } from "../locales";
import { DamagedFiles } from "./SealDamaged";

export default function SealMissing({
  missing,
  unread,
  closed,
}: Readonly<{ missing: DamagedFile[]; unread: boolean; closed: boolean }>) {
  const elsewhere = missing.some((one) => one.on.length > 0);
  return (
    <>
      <DamagedFiles files={missing} />
      {unread ? (
        <p className="mt-2 text-[12.5px] text-soft">
          {/* No round reads a closed cloud, so a sync would never bring what is missing. */}
          {t(closed ? "sealMissingUnreadClosed" : "sealMissingUnread")}
        </p>
      ) : (
        <>
          <p className="mt-2 text-[12.5px]">{t("sealMissingWays")}</p>
          <ul className="mt-1 flex list-disc flex-col gap-1 pl-4 text-[12.5px] text-soft">
            {elsewhere && <li>{t("sealMissingThere")}</li>}
            <li>{t("sealMissingHere")}</li>
            <li>{t("sealMissingDelete")}</li>
          </ul>
        </>
      )}
    </>
  );
}
