import { dayIn } from "./day.ts";
import type { Words } from "./index.ts";

export const es: Words = {
  loading: "Cargando…",
  none: "Todavía no tienes notas.",
  failed: "No se pudo hacer. Inténtalo otra vez.",
  note: "¿De qué trata?",
  addSound: "Agregar una grabación",
  save: "Guardar",
  discard: "Descartar",
  waiting: "La nota espera a que decidas dónde va.",
  week: (days) => `Días con notas en la última semana: ${days}.`,
  day: dayIn("es"),
};
