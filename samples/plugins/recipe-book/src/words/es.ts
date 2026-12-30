import type { Words } from "./index.ts";
import { timeIn } from "./time.ts";

export const es: Words = {
  loading: "Cargando…",
  none: "Todavía no tienes recetas.",
  failed: "No se pudo hacer. Inténtalo otra vez.",
  untitled: "Sin título",
  folder: "Recetas",
  make: "Nueva receta",
  bring: "Traer una de un archivo",
  fresh: "Nueva receta",
  blank: "## Ingredientes\n\n- \n\n## Pasos\n\n1. ",
  recipe: "Receta",
  save: "Guardar",
  discard: "Descartar los cambios",
  addPhoto: "Agregar una foto",
  cook: "La cociné hoy",
  cooked: (day) => `Última vez: ${day}`,
  ingredients: "Ingredientes",
  buy: "Agregarlos a mis tareas",
  bought: (tasks) => (tasks === 1 ? "Se agregó 1 tarea." : `Se agregaron ${tasks} tareas.`),
  keep: "Conservar esta versión",
  versions: "Versiones",
  goBack: "Volver a ella",
  waiting: "Alguien más cambió la receta. Tus cambios esperan tu decisión.",
  time: timeIn("es"),
};
