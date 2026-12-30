import { useId, useRef } from "react";
import { fill, t } from "../locales";
import type { AddressAsked } from "../plugins/asking";
import { type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { mild, strong } from "./Rows";
import { useSeenToEnd } from "./seenToEnd";

export default function AddressAsking({ asked, question }: Asking<AddressAsked>) {
  const end = useRef<HTMLSpanElement>(null);
  const why = useId();
  const seen = useSeenToEnd(end, asked);
  const { ready, busy, trouble, no, yes } = useAnswer(question);
  return (
    <Modal title={fill("pluginAddressTitle", asked.plugin)} wide uncalled onClose={no}>
      <section
        aria-label={t("pluginAddressSaid")}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the keys scroll a long address, so Tab has to reach it
        tabIndex={0}
        className="max-h-[40vh] overflow-auto rounded-[10px] border border-hair px-3 py-2 text-[12.5px] text-ink"
      >
        <PathSaid at={asked.address} />
        <span ref={end} className="block h-px" />
      </section>
      <p className="mt-3 text-[12.5px] leading-relaxed text-soft">{t("pluginAddressWhy")}</p>
      <Trouble said={trouble} />
      <div className="mt-5 flex items-center justify-end gap-2">
        <p id={why} role="status" className="mr-auto text-[11.5px] text-faint">
          {!seen && t("pluginAddressUnseen")}
        </p>
        <button type="button" className={mild} disabled={busy} onClick={no}>
          {t("pluginAddressNo")}
        </button>
        <button
          type="button"
          className={strong}
          disabled={!ready || !seen}
          aria-describedby={why}
          onClick={() => yes([])}
        >
          {t("pluginAddressYes")}
        </button>
      </div>
    </Modal>
  );
}
