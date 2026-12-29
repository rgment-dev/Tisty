import type { Words } from "./index.ts";

export const en: Words = {
  start: "Start a conversation",
  none: "You have no conversations yet.",
  loading: "Loading…",
  failed: "It could not be done. Try again.",
  back: "All conversations",
  stop: "Stop",
  close: "Close the conversation",
  handOff: "Go on in the terminal",
  you: "You",
  quote: "Quote",
  thought: "What it thought",
  state: {
    working: "The agent is working…",
    asking: "The agent is waiting for your answer in Tisty.",
    resting: "Waiting for your message.",
    closed: "Closed.",
  },
  step: { pending: "to do", running: "under way", done: "done", failed: "not done" },
};
