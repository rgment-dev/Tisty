import { useState } from "react";
import { t } from "../locales";
import LanguageReview from "./LanguageReview";
import SharedDetail from "./SharedDetail";
import ShareWay from "./ShareWay";
import { useSharedRow } from "./sharedRow";

const TONE = { warn: "text-hue-amber", bad: "text-hue-red" } as const;

interface Props {
  readonly id: string;
  readonly title: string;
  readonly onKeep: () => Promise<unknown> | undefined;
  readonly onError: (problem: unknown) => void;
}

/** What the column beside a document tells of its share, where a plugin draws the document and leaves no column. */
export default function SharedLine({ id, title, onKeep, onError }: Props) {
  const [open, setOpen] = useState(false);
  const shared = useSharedRow(id, onError, onKeep);
  const { panel } = shared;
  const told = shared.shared && panel?.kind === "held" ? panel : null;
  return (
    <>
      {told && (
        <>
          <span className="min-w-0 truncate">
            {told.label} · <span className={told.tone && TONE[told.tone]}>{told.gist}</span>
          </span>
          <button
            type="button"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
            className="shrink-0 rounded-md px-2 py-1 text-accent hover:bg-hover"
          >
            {t(open ? "agentSharedHide" : "agentSee")}
          </button>
          {open && <SharedDetail panel={told} />}
        </>
      )}
      {shared.asking && (
        <ShareWay
          doc={id}
          title={title}
          termsOnly={shared.termsOnly}
          onTermsAccepted={shared.onTermsAccepted}
          onShared={shared.onShared}
          onClose={shared.onClosed}
          onError={onError}
        />
      )}
      {shared.reviewing && (
        <LanguageReview
          doc={id}
          word={shared.reviewing}
          onDone={shared.onReviewed}
          onClose={shared.onReviewClosed}
          onError={onError}
        />
      )}
    </>
  );
}
