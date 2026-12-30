import type { Words } from "./index.ts";

export const fr: Words = {
  question: "Que voulez-vous demander ?",
  ask: "Demander",
  close: "Terminer la conversation",
  keep: "Garder en document",
  kept: "La réponse est maintenant un document.",
  failed: "Cela n'a pas pu être fait. Réessayez.",
  state: {
    working: "L'agent répond…",
    asking: "L'agent attend votre réponse dans Tisty.",
    resting: "Il attend une question : envoyez la vôtre depuis le champ de Tisty.",
    closed: "La conversation est terminée.",
  },
};
