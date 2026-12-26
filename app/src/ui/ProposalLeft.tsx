import HereNote from "./HereNote";
import { type CardProps, useProposal } from "./useProposal";

/** Words not approved under a change that waits, where no card of the document is drawn: they are answered first. */
export default function ProposalLeft({ card }: { card: CardProps }) {
  const hands = useProposal(card);
  const { doc } = card;
  if (!doc.proposal || doc.here !== "notAgreed") return null;
  return (
    <div className="proposal-left">
      <HereNote
        here={doc.here}
        called={doc.called}
        rivals={doc.rivals}
        agreeing={doc.agreeing}
        onTake={hands.take}
        onAgree={hands.agree}
        onSettle={hands.settle}
      />
    </div>
  );
}
