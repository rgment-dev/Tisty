/** The day and the hour of a moment, as a language says them. */
export const timeIn = (language: string) => {
  const format = new Intl.DateTimeFormat(language, { dateStyle: "medium", timeStyle: "short" });
  return (at: string): string => format.format(new Date(at));
};
