# Cambios de la API

## 1.1.0

Requiere Tisty 1.61.0 o posterior. Un plugin creado para la 1.0.0 funciona sin cambios, salvo que cree skills o hooks sin todos sus datos, muestre un documento con `layout` igual a `days` o use `sheet.resize`.

- El manifiesto admite `icon`, el icono del plugin.
- Una sección de un árbol y un documento enviado con `tree.show` pueden llevar `icon`.
- Un modo de captura admite `shortcut`: la persona elige las teclas que lo abren.
- Iconos nuevos: `wand`, `hook`, `list-check`, `brain` y `shapes`.
- `ui.open` admite `history`, que abre las versiones anteriores de un documento.
- `ui.open` admite `section` con `settings`, que abre una página de la configuración de Tisty: `agents`.
- `docs.openLink` abre un enlace de un documento, justo después de un clic de la persona.
- `docs.listEntries` devuelve un documento por sus entradas: los días de un diario, las notas de la hoja de ideas o las secciones de cualquier otro.
- Una hoja o una tarjeta indica con `panel` si el panel lateral del documento se muestra, y con `hides` qué opciones no lleva su menú.
- Un árbol define el nombre, el icono y el color de su carpeta con `folder`, la página que se abre con ella con `page` y `opens`, y con `hides` qué opciones no llevan sus menús. La página recibe los cambios con `folder.changed`, y `ui.open` la abre con `page`.
- Si un error deja vacía la página de una carpeta al abrirse, la carpeta se abre como cualquier otra. Requiere la carpeta `sdk` de esta versión.
- Llamadas nuevas: `agents.listDrafts` y `agents.resolveDraft`, para lo que propusieron los agentes y la persona todavía no responde.
- `docs.draw` devuelve esas entradas dibujadas en HTML, con las imágenes, las fórmulas y los diagramas dentro, y `words.css`, del SDK, les da el aspecto de Tisty.
- Una hoja admite `row`, la entrada de su tipo en la barra lateral y en la paleta de comandos.
- `ui.setItems` admite `row` como `kind`, para el número de esa entrada o para ocultarla. También funciona con `ui.sheets` o `ui.sheets-others`.
- El `menu` de una hoja funciona en cualquier tipo de documento.
- Llamadas nuevas: `agents.getChanges` y `agents.resolveChange`, para el cambio de un agente y las palabras que la persona no aprobó.
- `agents.keep` admite `theirs`, que deja la skill que el agente ya tenía, y `tisty` ahora escribe sobre ella.
- `agents.check` entrega `hookAgents`, los agentes que admiten hooks.
- Una tarjeta indica en `shows` que dibuja el cambio que espera, y puede pedir `agents.getChanges` por adelantado.
- `agents.createSkill` y `agents.createHook` necesitan todos los datos de lo que crean y, si falta alguno, responden `invalid`. Tisty ya no muestra un formulario propio.
- Las filas `tisty` de `tree.show` se retiran: se aceptan y no muestran nada.
- Una tarjeta indica en `reading` que su documento se abre para leer.
- Llamadas nuevas: `agents.setHeader`, para cambiar el nombre y la descripción de una skill o cuándo se ejecuta un hook, y `card.setEditing`, para abrir el documento de una tarjeta y escribir en él.
- `agents.runSync` vuelve a sincronizar los archivos de los agentes, y `agents.setSync` pausa o reanuda la sincronización.
- `docs.updateEntry` cambia el texto de una de esas entradas y `docs.deleteEntry` pide a la persona quitarla. Las dos sirven también en el diario.
- Lo que un plugin escribe en el diario o en las ideas queda a nombre de la persona si hizo clic o tecleó en su hoja justo antes, o si es exactamente lo que escribió en la captura rápida. La regla es la misma para todos los plugins.
- La página de una hoja ocupa el lugar entero del documento, también en el diario. `layout` ya no hace falta y `sheet.resize` desaparece.
- `sheet.hold` se rechaza con `unfit` en el diario, cuyos días se cambian uno por uno.

## 1.0.0

Primera versión pública de la API. Requiere Tisty 1.61.0 o posterior.
