export const en = {
  loading: "Loading…",
  failed: "It could not be done. Try again.",
  noFolder: "Choose the folder of Tisty to keep in step.",
  noTarget: "Choose the folder of this computer.",
  chooseFolder: "Choose the folder of Tisty",
  changeFolder: "Change the folder of Tisty",
  chooseTarget: "Choose the folder of the computer",
  changeTarget: "Change the folder of the computer",
  begin: "Start",
  run: "Bring up to date",
  pause: "Pause",
  resume: "Go on",
  stop: "Stop",
  decide: "Decide",
  versions: "Earlier versions",
  noVersions: "There are no earlier versions of it.",
  goBack: "Go back to this one",
  started: "It has started: what changes on one side changes on the other.",
  upToDate: "Every file is up to date.",
  waiting: "Something waits for you to decide.",
  unnamed: (count: number) =>
    count === 1
      ? "One document goes there. Let the plugin read your documents to see its file here."
      : `${count} documents go there. Let the plugin read your documents to see their files here.`,
  target: {
    ready: (title: string) => `The files are in “${title}”.`,
    missing: (title: string) => `“${title}” is not there now.`,
    unset: (title: string) => `Say where “${title}” goes on this computer.`,
    barred: (title: string) => `The system does not let Tisty into “${title}”.`,
    moved: (title: string) => `“${title}” is somewhere else now. Choose it again.`,
    stopped: (title: string) => `“${title}” is in a Linux that is not running.`,
  },
};
