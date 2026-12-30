const inUtc = (language: string, how: Intl.DateTimeFormatOptions) => {
  const format = new Intl.DateTimeFormat(language, { ...how, timeZone: "UTC" });
  return (day: string): string => format.format(new Date(`${day}T00:00:00Z`));
};

/** How a language says a month and a day. */
export const datesIn = (language: string) => ({
  month: inUtc(language, { month: "long", year: "numeric" }),
  weekday: inUtc(language, { weekday: "short" }),
  day: inUtc(language, { weekday: "long", day: "numeric", month: "long" }),
});
