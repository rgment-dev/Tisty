import type { Words } from "./index.ts";

export const fr: Words = {
  loading: "Chargement…",
  failed: "Cela n'a pas pu être fait. Réessayez.",
  noFolder: "Choisissez le dossier de Tisty à garder à jour.",
  noTarget: "Choisissez le dossier de cet ordinateur.",
  chooseFolder: "Choisir le dossier de Tisty",
  changeFolder: "Changer le dossier de Tisty",
  chooseTarget: "Choisir le dossier de l'ordinateur",
  changeTarget: "Changer le dossier de l'ordinateur",
  begin: "Commencer",
  run: "Mettre à jour",
  pause: "Mettre en pause",
  resume: "Reprendre",
  stop: "Arrêter",
  decide: "Décider",
  versions: "Versions précédentes",
  noVersions: "Il n'a pas de version précédente.",
  goBack: "Revenir à celle-ci",
  started: "C'est parti : ce qui change d'un côté change de l'autre.",
  upToDate: "Tous les fichiers sont à jour.",
  waiting: "Quelque chose attend votre décision.",
  unnamed: (count) =>
    count === 1
      ? "Un document va là. Laissez l'extension lire vos documents pour voir son fichier ici."
      : `${count} documents vont là. Laissez l'extension lire vos documents pour voir leurs fichiers ici.`,
  target: {
    ready: (title) => `Les fichiers sont dans « ${title} ».`,
    missing: (title) => `« ${title} » n'est pas là pour le moment.`,
    unset: (title) => `Dites où va « ${title} » sur cet ordinateur.`,
    barred: (title) => `Le système ne laisse pas Tisty entrer dans « ${title} ».`,
    moved: (title) => `« ${title} » est ailleurs maintenant. Choisissez-le à nouveau.`,
    stopped: (title) => `« ${title} » est dans un Linux qui n'est pas en marche.`,
  },
};
