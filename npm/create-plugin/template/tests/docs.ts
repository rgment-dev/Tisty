import type { DocListed, DocRead } from "tisty-api";

let made = 0;

/** A document as docs.list gives it, and whatever else a test needs of it. */
export function doc(title: string, more: Partial<DocListed> = {}): DocListed {
  made += 1;
  return {
    id: `doc-${made}.md`,
    title,
    kind: "doc",
    above: null,
    pageOf: null,
    folder: null,
    position: made,
    tags: [],
    language: null,
    fields: null,
    wordsFields: null,
    createdAt: null,
    changedAt: null,
    by: null,
    archived: false,
    locked: false,
    flagged: false,
    ...more,
  };
}

/** What docs.get gives of it, with these words. */
export function read(listed: DocListed, text: string, more: Partial<DocRead> = {}): DocRead {
  const { above, position, ...card } = listed;
  return {
    ...card,
    body: { text, cut: false },
    print: `print-${card.id}`,
    next: null,
    ideasFlagged: [],
    ...more,
  };
}
