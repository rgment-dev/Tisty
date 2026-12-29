import type { Words } from "./index.ts";

export const en: Words = {
  start: "Start a conversation",
  about: { doc: "Talk about this document", task: "Talk about this task" },
  none: "You have no conversations yet.",
  loading: "Loading…",
  failed: "It could not be done. Try again.",
  back: "All conversations",
  stop: "Stop",
  close: "Close the conversation",
  handOff: "Go on in the terminal",
  save: "Save as a document",
  saved: "It is saved as a document, and what is said next is added to it.",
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
