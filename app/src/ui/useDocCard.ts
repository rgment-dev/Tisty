import { useCardFell } from "../plugins/calls/interface/around";
import { useCardHere, useGivenCard } from "../plugins/calls/interface/cards";
import { useCardsKept, useCardWaited } from "../plugins/calls/interface/useCardStanding";
import { fileOfCard, leftBehind } from "./cardAhead";
import type { CardShown } from "./useProposal";

interface Over {
  readonly file: string | undefined;
  /** An agent's file is lent a card by its folder, and is given none by the person. */
  readonly ofAgent: boolean;
  readonly bolted: boolean;
  readonly standsAt: string;
  /** Seen as Markdown it is a document with no card, whoever would draw one. */
  readonly plain: boolean;
}

/** Which card stands over the open document: the one its folder lends it, or the one the person has it given. */
export function useDocCard({ file, ofAgent, bolted, standsAt, plain }: Over) {
  const down = useCardFell(file);
  const here = useCardHere(file && ofAgent ? file : "", String(bolted));
  const given = useGivenCard(file && !ofAgent ? file : "", standsAt);
  const on = !down && !plain && (here.waiting || here.mounted !== null);
  return { down, here, given, on };
}

interface Standing {
  readonly file: string | undefined;
  readonly carded: boolean;
  readonly card: CardShown["card"] | null;
  readonly drawn: ReadonlySet<string>;
  readonly behind: boolean;
  readonly whole: boolean;
}

/** Whether the document still waits to be seen with its card, and the cards kept drawn behind it. */
export function useDocCardStanding({ file, carded, card, drawn, behind, whole }: Standing) {
  const wait = useCardWaited({
    file,
    carded,
    drawn: card !== null && drawn.has(card.file),
    behind,
    whole,
  });
  const kept = useCardsKept(card && leftBehind({ card }), fileOfCard, drawn);
  return { wait, kept };
}
