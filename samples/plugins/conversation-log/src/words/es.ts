import type { Words } from "./index.ts";

export const es: Words = {
  loading: "Cargando…",
  failed: "No se pudo hacer. Inténtalo otra vez.",
  none: "Elige la carpeta donde están las conversaciones.",
  choose: "Elegir la carpeta",
  change: "Cambiar la carpeta",
  bring: "Traerlas",
  stop: "Detener",
  done: "Ya vienen: desde ahora cada conversación tiene su documento.",
  waiting: "Algunas esperan tu decisión.",
  unnamed: (count) =>
    count === 1
      ? "Vino una conversación. Deja que el complemento lea tus documentos para verla aquí."
      : `Vinieron ${count} conversaciones. Deja que el complemento lea tus documentos para verlas aquí.`,
  source: {
    ready: (title) => `Vienen de «${title}».`,
    missing: (title) => `«${title}» no está ahora.`,
    unset: (title) => `Di dónde está «${title}» en este equipo.`,
    barred: (title) => `El sistema no deja entrar a Tisty en «${title}».`,
    moved: (title) => `«${title}» está ahora en otro sitio. Elígela otra vez.`,
    stopped: (title) => `«${title}» está en un Linux que no está en marcha.`,
  },
};
