import type { Words } from "./index.ts";
import { timeIn } from "./time.ts";

export const fr: Words = {
  loading: "Chargement…",
  none: "Vous n'avez pas encore de recettes.",
  failed: "Cela n'a pas pu être fait. Réessayez.",
  untitled: "Sans titre",
  folder: "Recettes",
  make: "Nouvelle recette",
  bring: "En prendre une dans un fichier",
  fresh: "Nouvelle recette",
  blank: "## Ingrédients\n\n- \n\n## Étapes\n\n1. ",
  recipe: "Recette",
  save: "Enregistrer",
  discard: "Abandonner les modifications",
  addPhoto: "Ajouter une photo",
  cook: "Je l'ai cuisinée aujourd'hui",
  cooked: (day) => `Dernière fois : ${day}`,
  ingredients: "Ingrédients",
  buy: "Les ajouter à mes tâches",
  bought: (tasks) => (tasks === 1 ? "1 tâche ajoutée." : `${tasks} tâches ajoutées.`),
  keep: "Garder cette version",
  versions: "Versions",
  goBack: "Y revenir",
  waiting: "Quelqu'un d'autre a modifié la recette. Vos modifications attendent votre décision.",
  time: timeIn("fr"),
};
