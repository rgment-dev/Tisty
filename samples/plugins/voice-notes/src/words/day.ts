/** A day as a language says it. The one Tisty wrote, wherever the person lives. */
export const dayIn = (language: string) => {
  const how = { weekday: "long", day: "numeric", month: "long", timeZone: "UTC" } as const;
  const format = new Intl.DateTimeFormat(language, how);
  return (day: string): string => format.format(new Date(`${day}T00:00:00Z`));
};
