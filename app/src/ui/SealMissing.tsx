import type { DamagedFile } from "../core";
import { t } from "../locales";
import { DamagedFiles } from "./SealDamaged";

export default function SealMissing({
  missing,
  unread,
}: Readonly<{ missing: DamagedFile[]; unread: boolean }>) {
  const elsewhere = missing.some((one) => one.on.length > 0);
  return (
    <>
      <DamagedFiles files={missing} />
      {unread ? (
        <p className="mt-2 text-[12.5px] text-soft">{t("sealMissingUnread")}</p>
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
