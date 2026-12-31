import LaidCards from "../plugins/calls/interface/LaidCards";
import { CardComing, CardLate } from "./CardComing";
import { fileOfCard } from "./cardAhead";
import LentCard from "./LentCard";
import type { CardShown } from "./useProposal";

interface Props {
  readonly over: {
    readonly card: CardShown | null;
    readonly next: CardShown | null;
    readonly leaving: boolean;
  };
  /** The card of the document on its way. */
  readonly ahead: CardShown | null;
  /** Those of documents already left, drawn still. */
  readonly kept: readonly CardShown[];
  readonly wait: { readonly waits: boolean; readonly late: boolean };
  readonly writing: boolean;
  readonly onStands: (file: string) => void;
  readonly onGone: (file: string) => void;
  readonly onFailed: (name: string) => void;
}

/** What stands over the words of a document with a card: the card, or what is said until it is drawn. */
export default function CardsOver(props: Readonly<Props>) {
  const { over, ahead, kept, wait, writing, onStands, onGone, onFailed } = props;
  const { card, next, leaving } = over;
  const awake = new Set([card, next, ahead].flatMap((one) => (one ? [fileOfCard(one)] : [])));
  return (
    <>
      {wait.waits && <CardComing />}
      {wait.late && <CardLate />}
      <LaidCards
        shown={wait.late ? null : card}
        unseen={[card, next, ahead, ...kept]}
        leaving={leaving}
        veiled={wait.waits}
        fileOf={fileOfCard}
        draw={(one) => {
          const file = fileOfCard(one);
          const asleep = !awake.has(file);
          return (
            <LentCard
              {...one}
              writing={writing}
              asleep={asleep}
              onDrawn={() => {
                onStands(file);
                one.onDrawn?.();
              }}
              onGone={() => onGone(file)}
              // One that fails out of sight is let go, so its document draws it anew and a second failure is said.
              onFailed={one === card ? onFailed : asleep ? () => onGone(file) : undefined}
            />
          );
        }}
      />
    </>
  );
}
