import type { CSSProperties } from "react";
import ClashNotice from "./ClashNotice";
import ProposalBar from "./ProposalBar";
import ReviewNotice from "./ReviewNotice";
import { type CardProps, type Page, settledOn } from "./useProposal";

interface Props {
  /** The document open, once nothing keeps it from being written. */
  readonly doc: string | null;
  readonly card: CardProps | null;
  readonly carded: boolean;
  readonly went: boolean;
  readonly page: Page;
  readonly style: CSSProperties;
}

/** All that waits for the person in a document, whoever left it. */
export default function WaitingHere({ doc, card, carded, went, page, style }: Props) {
  return (
    <>
      {card && (
        <ProposalBar
          key={`left ${card.file}`}
          card={card}
          carded={carded}
          went={went}
          style={style}
        />
      )}
      {doc && (
        <ReviewNotice
          key={`proposed ${doc}`}
          doc={doc}
          style={style}
          onSettle={() => settledOn(page)}
          onTaken={async () => {
            await page.reread(doc);
          }}
          onError={page.onError}
        />
      )}
      {doc && (
        <ClashNotice
          key={`torn ${doc}`}
          doc={doc}
          style={style}
          onSettle={() => settledOn(page)}
          onError={page.onError}
        />
      )}
    </>
  );
}
