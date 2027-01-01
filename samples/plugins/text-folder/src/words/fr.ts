import type { Words } from "./index.ts";

export const fr: Words = {
  loading: "Chargement…",
  failed: "Cela n'a pas pu être fait. Réessayez.",
  none: "Choisissez un dossier, et chaque texte qu'il contient devient un document.",
  choose: "Choisir le dossier",
  here: "Dire où il est sur cet ordinateur",
  bring: "Les apporter aussi sur cet ordinateur",
  stop: "Arrêter",
  came: (count) => (count === 1 ? "Un document est arrivé." : `${count} documents sont arrivés.`),
};
