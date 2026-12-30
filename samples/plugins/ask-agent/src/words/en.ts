import type { Words } from "./index.ts";

export const en: Words = {
  question: "What do you want to ask?",
  ask: "Ask",
  close: "End the conversation",
  keep: "Keep as a document",
  kept: "The answer is a document now.",
  failed: "That could not be done. Try again.",
  state: {
    working: "The agent is answering…",
    asking: "The agent waits for your answer in Tisty.",
    resting: "It waits for a question: send yours from Tisty's field.",
    closed: "The conversation ended.",
  },
};
