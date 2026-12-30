import type { Words } from "./index.ts";

export const es: Words = {
  loading: "Cargando…",
  failed: "No se pudo hacer. Inténtalo otra vez.",
  noFolder: "Elige la carpeta de Tisty que quieres copiar.",
  noTarget: "Elige dónde escribir los archivos.",
  chooseFolder: "Elegir la carpeta de Tisty",
  changeFolder: "Cambiar la carpeta de Tisty",
  chooseTarget: "Elegir dónde escribir",
  changeTarget: "Cambiar dónde escribir",
  begin: "Empezar",
  run: "Poner al día",
  pause: "Pausar",
  resume: "Seguir",
  stop: "Detener",
  decide: "Decidir",
  started: "Ya empezó: desde ahora cada documento de la carpeta tiene su archivo.",
  upToDate: "Todos los archivos están al día.",
  waiting: "Algo espera tu decisión.",
  target: {
    ready: (title) => `Los archivos van en «${title}».`,
    missing: (title) => `«${title}» no está ahora.`,
    unset: (title) => `Di dónde va «${title}» en este equipo.`,
    "not-here": (title) => `«${title}» no va en este equipo.`,
    barred: (title) => `El sistema no deja entrar a Tisty en «${title}».`,
  },
};
