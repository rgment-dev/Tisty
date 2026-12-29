/** The words as a quote, with room under it to answer. */
export const quoted = (text: string): string =>
  `${text
    .trim()
    .split("\n")
    .map((line) => `> ${line}`)
    .join("\n")}\n\n`;
