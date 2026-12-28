import LaidCards from "../plugins/LaidCards";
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
  const unseen = wait.waits || wait.late;
  const awake = new Set([card, next, ahead].flatMap((one) => (one ? [fileOfCard(one)] : [])));
  return (
    <>
      {wait.waits && <CardComing />}
      {wait.late && <CardLate />}
      <LaidCards
        shown={unseen ? null : card}
        unseen={[card, next, ahead, ...kept]}
        leaving={leaving}
        fileOf={fileOfCard}
        draw={(one) => {
          const file = fileOfCard(one);
          return (
            <LentCard
              {...one}
              writing={writing}
              asleep={!awake.has(file)}
              onDrawn={() => {
                onStands(file);
                one.onDrawn?.();
              }}
              onGone={() => onGone(file)}
              onFailed={one === card ? onFailed : undefined}
            />
          );
        }}
      />
    </>
  );
}
