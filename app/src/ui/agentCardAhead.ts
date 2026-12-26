import { type AgentDoc, agentDoc, carded } from "../agentDocs";
import type { Filed } from "../core";
import { filed } from "../paging";
import type { CardShown } from "./AgentCard";
import { cardFor, type Page } from "./useProposal";

export interface AgentAhead {
  readonly file: string;
  readonly body: string;
  readonly doc: AgentDoc;
}

const untold = () => undefined;

export const agentAhead = async (
  file: string,
  words: () => Promise<string>,
): Promise<AgentAhead | null> => {
  const reading = agentDoc(file);
  reading.catch(untold);
  const body = await words();
  if (!carded(body)) return null;
  const doc = await reading;
  return doc && { file, body, doc };
};

export const cardAheadOf = (
  { file, body, doc }: AgentAhead,
  known: Filed[],
  page: Page,
  drawn: (file: string) => void,
): CardShown | null => {
  const own = filed(known, file);
  const locked = Boolean(own?.locked || own?.away);
  const card = cardFor({ doc, editing: false, onEdit: untold }, own, { ...page, locked });
  return card && { card, body, onRewrite: untold, onDrawn: () => drawn(file) };
};

/** Its document is no longer the one open, so nothing it still hears may read it back over the new one. */
export const leftBehind = (shown: CardShown): CardShown => ({
  ...shown,
  onRewrite: untold,
  card: { ...shown.card, onEdit: untold, onTaken: () => Promise.resolve() },
});
