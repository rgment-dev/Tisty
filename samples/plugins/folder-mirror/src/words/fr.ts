import type { Words } from "./index.ts";

export const fr: Words = {
  loading: "Chargement…",
  failed: "Cela n'a pas pu être fait. Réessayez.",
  noFolder: "Choisissez le dossier de Tisty à copier.",
  noTarget: "Choisissez où écrire les fichiers.",
  chooseFolder: "Choisir le dossier de Tisty",
  changeFolder: "Changer le dossier de Tisty",
  chooseTarget: "Choisir où écrire",
  changeTarget: "Changer où écrire",
  begin: "Commencer",
  run: "Mettre à jour",
  pause: "Mettre en pause",
  resume: "Reprendre",
  stop: "Arrêter",
  decide: "Décider",
  started: "C'est parti : dès maintenant, chaque document du dossier a son fichier.",
  upToDate: "Tous les fichiers sont à jour.",
  waiting: "Quelque chose attend votre décision.",
  target: {
    ready: (title) => `Les fichiers vont dans « ${title} ».`,
    missing: (title) => `« ${title} » n'est pas là pour le moment.`,
    unset: (title) => `Dites où va « ${title} » sur cet ordinateur.`,
    "not-here": (title) => `« ${title} » ne va pas sur cet ordinateur.`,
    barred: (title) => `Le système ne laisse pas Tisty entrer dans « ${title} ».`,
  },
};
