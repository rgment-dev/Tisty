import type { Words } from "./index.ts";

export const fr: Words = {
  loading: "Chargement…",
  failed: "Cela n'a pas pu être fait. Réessayez.",
  noList: "Sans liste",
  done: "Faites aujourd'hui",
  column: (name, tasks) => `${name} (${tasks})`,
  moveTo: (title) => `Colonne de ${title}`,
};
