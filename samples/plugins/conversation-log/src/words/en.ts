export const en = {
  loading: "Loading…",
  failed: "It could not be done. Try again.",
  none: "Choose the folder where the conversations are.",
  choose: "Choose the folder",
  change: "Change the folder",
  bring: "Bring them",
  stop: "Stop",
  done: "They are coming: each conversation has its document from now on.",
  waiting: "Some of them wait for you to decide.",
  source: {
    ready: (title: string) => `They come from “${title}”.`,
    missing: (title: string) => `“${title}” is not there now.`,
    unset: (title: string) => `Say where “${title}” is on this computer.`,
    "not-here": (title: string) => `“${title}” is not on this computer.`,
    barred: (title: string) => `The system does not let Tisty into “${title}”.`,
  },
};
