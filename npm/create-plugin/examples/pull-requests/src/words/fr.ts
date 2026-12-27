import type { Words } from "./index.ts";
import { timeIn } from "./time.ts";

export const fr: Words = {
  never: "GitHub n'a pas encore été consulté.",
  checking: "Consultation de GitHub…",
  found: (pulls, time) =>
    `${pulls > 1 ? `${pulls} pull requests ouvertes ont` : `${pulls} pull request ouverte a`} l'étiquette. Dernière vérification : ${time}.`,
  time: timeIn("fr"),
  checkNow: "Vérifier maintenant",
  openSettings: "Ouvrir les réglages",
  trouble: {
    settings: () =>
      "Ajoute le dépôt, sous la forme propriétaire/nom, l'étiquette et le jeton dans les réglages.",
    token: () =>
      "GitHub n'a pas accepté le jeton. Il a peut-être expiré : enregistres-en un nouveau dans les réglages.",
    missing: () =>
      "GitHub ne trouve pas ce dépôt, ou le jeton ne peut pas le lire. Vérifie les deux dans les réglages.",
    limit: (time) => `GitHub a demandé d'attendre. Prochaine vérification : ${time}.`,
    offline: (time) =>
      `Impossible de joindre GitHub. Vérifie ta connexion. Prochaine vérification : ${time}.`,
    odd: (time) => `La vérification n'a pas pu aboutir. Prochaine vérification : ${time}.`,
    denied: () => "Il manque une autorisation au plugin. Accorde-la dans les réglages.",
  },
};
