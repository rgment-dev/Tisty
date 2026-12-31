import type { Words } from "./index.ts";

export const es: Words = {
  loading: "Cargando…",
  failed: "No se pudo hacer. Inténtalo otra vez.",
  noFolder: "Elige la carpeta de Tisty que quieres mantener al día.",
  noTarget: "Elige la carpeta de este equipo.",
  chooseFolder: "Elegir la carpeta de Tisty",
  changeFolder: "Cambiar la carpeta de Tisty",
  chooseTarget: "Elegir la carpeta del equipo",
  changeTarget: "Cambiar la carpeta del equipo",
  begin: "Empezar",
  run: "Poner al día",
  pause: "Pausar",
  resume: "Seguir",
  stop: "Detener",
  decide: "Decidir",
  versions: "Versiones anteriores",
  noVersions: "No tiene versiones anteriores.",
  goBack: "Volver a esta",
  started: "Ya empezó: lo que cambie en un lado cambia en el otro.",
  upToDate: "Todos los archivos están al día.",
  waiting: "Algo espera tu decisión.",
  unnamed: (count) =>
    count === 1
      ? "Un documento va ahí. Deja que el complemento lea tus documentos para ver aquí su archivo."
      : `${count} documentos van ahí. Deja que el complemento lea tus documentos para ver aquí sus archivos.`,
  target: {
    ready: (title) => `Los archivos están en «${title}».`,
    missing: (title) => `«${title}» no está ahora.`,
    unset: (title) => `Di dónde va «${title}» en este equipo.`,
    barred: (title) => `El sistema no deja entrar a Tisty en «${title}».`,
    moved: (title) => `«${title}» está ahora en otro sitio. Elígela otra vez.`,
    stopped: (title) => `«${title}» está en un Linux que no está en marcha.`,
  },
};
