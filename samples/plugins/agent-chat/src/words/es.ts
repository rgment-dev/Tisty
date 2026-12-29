import type { Words } from "./index.ts";

export const es: Words = {
  start: "Iniciar una conversación",
  about: { doc: "Hablar de este documento", task: "Hablar de esta tarea" },
  none: "Todavía no tienes conversaciones.",
  loading: "Cargando…",
  failed: "No se pudo hacer. Inténtalo otra vez.",
  back: "Todas las conversaciones",
  stop: "Detener",
  close: "Cerrar la conversación",
  handOff: "Seguir en la terminal",
  save: "Guardar como documento",
  saved: "Está guardada como documento, y lo que se diga después se agrega.",
  you: "Tú",
  quote: "Citar",
  thought: "Lo que pensó",
  state: {
    working: "El agente está trabajando…",
    asking: "El agente espera tu respuesta en Tisty.",
    resting: "Espera tu mensaje.",
    closed: "Cerrada.",
  },
  step: { pending: "por hacer", running: "en curso", done: "hecho", failed: "no se hizo" },
};
