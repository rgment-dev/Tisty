import { timeIn } from "./time.ts";

export const en = {
  never: "GitHub has not been checked yet.",
  checking: "Checking GitHub…",
  found: (pulls: number, time: string) =>
    `${pulls === 1 ? "1 open pull request has" : `${pulls} open pull requests have`} the label. Last check: ${time}.`,
  time: timeIn("en"),
  checkNow: "Check now",
  openSettings: "Open settings",
  trouble: {
    settings: () => "Add the repository, as owner/name, the label and the token in the settings.",
    token: () =>
      "GitHub did not accept the token. It may have expired: save a new one in the settings.",
    missing: () =>
      "GitHub does not find that repository, or the token cannot read it. Check both in the settings.",
    limit: (time: string) => `GitHub asked to wait. The next check is at ${time}.`,
    offline: (time: string) =>
      `GitHub could not be reached. Check your connection. The next check is at ${time}.`,
    odd: (time: string) => `The check could not be completed. The next one is at ${time}.`,
    denied: () => "The plugin lacks a permission. Allow it in the settings.",
  },
};
