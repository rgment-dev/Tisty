import type { Words } from "./index.ts";

export const fr: Words = {
  start: "Commencer une conversation",
  about: { doc: "Parler de ce document", task: "Parler de cette tâche" },
  none: "Vous n'avez pas encore de conversations.",
  loading: "Chargement…",
  failed: "Cela n'a pas pu être fait. Réessayez.",
  back: "Toutes les conversations",
  stop: "Arrêter",
  close: "Fermer la conversation",
  handOff: "Continuer dans le terminal",
  save: "Enregistrer comme document",
  saved: "Elle est enregistrée comme document, et la suite y est ajoutée.",
  you: "Vous",
  quote: "Citer",
  thought: "Ce qu'il a pensé",
  state: {
    working: "L'agent travaille…",
    asking: "L'agent attend votre réponse dans Tisty.",
    resting: "En attente de votre message.",
    closed: "Fermée.",
  },
  step: { pending: "à faire", running: "en cours", done: "fait", failed: "pas fait" },
};
