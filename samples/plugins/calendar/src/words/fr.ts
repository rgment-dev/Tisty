import { datesIn } from "./dates.ts";
import type { Words } from "./index.ts";

export const fr: Words = {
  ...datesIn("fr"),
  weekStart: 1,
  failed: "Cela n'a pas pu être fait. Réessayez.",
  last: "Mois précédent",
  next: "Mois suivant",
  goToday: "Aujourd'hui",
  chooseEvents: "Voir un fichier de calendrier",
  morning: "M'avertir chaque matin",
  turnedOff:
    "Vous avez désactivé cet avis dans les Réglages, et c'est là seulement qu'il se réactive.",
  complete: (title) => `Terminer ${title}`,
  today: (tasks) =>
    tasks === 1
      ? "Vous avez 1 tâche pour aujourd'hui."
      : `Vous avez ${tasks} tâches pour aujourd'hui.`,
};
