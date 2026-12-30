import { dayIn } from "./day.ts";
import type { Words } from "./index.ts";

export const fr: Words = {
  loading: "Chargement…",
  none: "Vous n'avez pas encore de notes.",
  failed: "Cela n'a pas pu être fait. Réessayez.",
  note: "De quoi s'agit-il ?",
  addSound: "Ajouter un enregistrement",
  save: "Enregistrer",
  discard: "Abandonner",
  waiting: "La note attend que vous décidiez où elle va.",
  week: (days) => `Jours avec des notes la semaine dernière : ${days}.`,
  day: dayIn("fr"),
};
