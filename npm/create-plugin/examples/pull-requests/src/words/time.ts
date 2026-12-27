/** An hour as a person reads it, with its day when it is not today. */
export function timeIn(language: string): (at: number) => string {
  const hour = new Intl.DateTimeFormat(language, { timeStyle: "short" });
  const whole = new Intl.DateTimeFormat(language, { dateStyle: "medium", timeStyle: "short" });
  return (at) => {
    const isToday = new Date(at).toDateString() === new Date().toDateString();
    return (isToday ? hour : whole).format(at);
  };
}
