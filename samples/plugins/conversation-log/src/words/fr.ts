import type { Words } from "./index.ts";

export const fr: Words = {
  loading: "Chargement…",
  failed: "Cela n'a pas pu être fait. Réessayez.",
  none: "Choisissez le dossier où sont les conversations.",
  choose: "Choisir le dossier",
  change: "Changer de dossier",
  bring: "Les apporter",
  stop: "Arrêter",
  done: "Elles arrivent : dès maintenant, chaque conversation a son document.",
  waiting: "Certaines attendent votre décision.",
  unnamed: (count) =>
    count === 1
      ? "Une conversation est arrivée. Laissez l'extension lire vos documents pour la voir ici."
      : `${count} conversations sont arrivées. Laissez l'extension lire vos documents pour les voir ici.`,
  source: {
    ready: (title) => `Elles viennent de « ${title} ».`,
    missing: (title) => `« ${title} » n'est pas là pour le moment.`,
    unset: (title) => `Dites où est « ${title} » sur cet ordinateur.`,
    barred: (title) => `Le système ne laisse pas Tisty entrer dans « ${title} ».`,
    moved: (title) => `« ${title} » est ailleurs maintenant. Choisissez-le à nouveau.`,
    stopped: (title) => `« ${title} » est dans un Linux qui n'est pas en marche.`,
  },
};
