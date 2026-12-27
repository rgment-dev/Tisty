/** Tells one diagram's words from another's, so a picture is shown only for the words it was drawn from. */
export const printOf = (source: string): string => {
  let hash = 0x811c9dc5;
  for (const one of source.replace(/\r/g, "").trimEnd())
    hash = Math.imul(hash ^ (one.codePointAt(0) ?? 0), 0x01000193);
  return (hash >>> 0).toString(16).padStart(8, "0");
};
