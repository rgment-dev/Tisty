import { useEffect, useRef, useState } from "react";
import { agentHead } from "../agentDocs";
import { keptApart } from "../keptApart";

interface Asked {
  readonly file: string | null;
  readonly body: string;
  /** Whether a card tells the header, so it is not among the words under it. */
  readonly keeps: boolean;
  /** Whether it is being written on, header and all. */
  readonly plain: boolean;
  /** The document whose words were refused for their header. */
  readonly misheaded: string | null;
  readonly carded: {
    readonly written: boolean;
    readonly writing: boolean;
    readonly onEdit: (on: boolean) => void;
  };
}

/** The start of the document that the page leaves to its card. */
export const useHeaderKept = ({ file, body, keeps, plain, misheaded, carded }: Asked): string => {
  const written = plain ? file : null;
  const [headerIn, setHeaderIn] = useState<string | null>(null);
  // The last words come as the editor closes and still hold their header, so the card takes it back a draw later.
  useEffect(() => setHeaderIn(written), [written]);
  // A header refused with its words is mended where it is written: the editor opens again on it.
  const mending = keeps && carded.written && !carded.writing && file !== null && misheaded === file;
  const editAgain = useRef(carded.onEdit);
  editAgain.current = carded.onEdit;
  useEffect(() => {
    if (mending) editAgain.current(true);
  }, [mending]);
  if (!keeps || file === null) return "";
  return plain || headerIn === file ? agentHead(body) : keptApart(body);
};
