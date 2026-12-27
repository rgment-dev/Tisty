# Cambios de la API

## 1.1.0

Requiere Tisty 1.61.0 o posterior. Un plugin creado para la 1.0.0 funciona sin cambios, salvo uno que muestre un documento con `layout` igual a `days` o use `sheet.resize`.

- El manifiesto admite `icon`, el icono del plugin.
- Una sección de un árbol y un documento enviado con `tree.show` pueden llevar `icon`.
- Iconos nuevos: `wand`, `hook`, `list-check`, `brain` y `shapes`.
- `ui.open` admite `history`, que abre las versiones anteriores de un documento.
- `docs.openLink` abre un enlace de un documento, justo después de un clic de la persona.
- `docs.listEntries` devuelve un documento por sus entradas: los días de un diario, las notas de la hoja de ideas o las secciones de cualquier otro.
- Llamadas nuevas: `agents.listDrafts` y `agents.resolveDraft`, para lo que propusieron los agentes y la persona todavía no responde.
- `docs.draw` devuelve esas entradas dibujadas en HTML, con las imágenes, las fórmulas y los diagramas dentro, y `words.css`, del SDK, les da el aspecto de Tisty.
- `docs.updateEntry` cambia el texto de una de esas entradas y `docs.deleteEntry` pide a la persona quitarla. Las dos sirven también en el diario.
- Lo que un plugin escribe en el diario o en las ideas queda a nombre de la persona si hizo clic o tecleó en su hoja justo antes, o si es exactamente lo que escribió en la captura rápida. La regla es la misma para todos los plugins.
- La página de una hoja ocupa el lugar entero del documento, también en el diario. `layout` ya no hace falta y `sheet.resize` desaparece.
- `sheet.hold` se rechaza con `unfit` en el diario, cuyos días se cambian uno por uno.

## 1.0.0

Primera versión pública de la API. Requiere Tisty 1.61.0 o posterior.
