const two = (part: number) => String(part).padStart(2, "0");

/** The day it is here, as Tisty writes it. */
export const dayOf = (now: Date): string =>
  `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
