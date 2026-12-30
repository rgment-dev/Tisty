import { fill, t } from "../locales";
import type { AddressAsked } from "../plugins/asking";
import { type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { mild, strong } from "./Rows";

export default function AddressAsking({ asked, question }: Asking<AddressAsked>) {
  const { ready, busy, trouble, no, yes } = useAnswer(question);
  return (
    <Modal title={fill("pluginAddressTitle", asked.plugin)} wide uncalled onClose={no}>
      <p className="max-h-[40vh] overflow-auto rounded-[10px] border border-hair px-3 py-2 text-[12.5px] text-ink">
        <PathSaid at={asked.address} />
      </p>
      <p className="mt-3 text-[12.5px] leading-relaxed text-soft">{t("pluginAddressWhy")}</p>
      <Trouble said={trouble} />
      <div className="mt-5 flex justify-end gap-2">
        <button type="button" className={mild} disabled={busy} onClick={no}>
          {t("pluginAddressNo")}
        </button>
        <button type="button" className={strong} disabled={!ready} onClick={() => yes([])}>
          {t("pluginAddressYes")}
        </button>
      </div>
    </Modal>
  );
}
