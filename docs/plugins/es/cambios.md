# Cambios de la API

## 1.1.0

Requiere Tisty 1.62.0 o posterior, que por ahora es una candidata: [cómo probarla](actualizar.md#probar-la-api-11). Un plugin escrito para la API 1.0 sigue funcionando sin ningún cambio.

### Novedades

- **Enterarse de lo que cambia:** `live.*` lee algo una vez y avisa al plugin cada vez que cambia. El SDK lo ofrece como [`watch`](sdk.md#livets).
- **Tareas y documentos:** `tasks.update`, `tasks.close`, `docs.setFields`, `docs.move` y `docs.createFolder`.
- **Borradores:** `drafts.*`, que Tisty guarda mientras la persona escribe.
- **Entradas por su id:** `docs.addEntry` y `docs.moveEntry` en cualquier documento, y `docs.removeEntries`.
- **Carpetas y archivos que elige la persona:** `places.*`, `files.*` y `mirror.*`, en un sentido o en ambos.
- **Versiones y propuestas:** `history.*` y `reviews.*`. Una propuesta no escribe nada hasta que la persona decide.
- **Datos del plugin:** `store.*` puede guardarlos en una tarea, un documento o una carpeta con `of`, y llevarlos a los otros equipos de la persona con `sync`.
- **Conversar con un agente:** `talks.*`, que se activa aparte del resto.
- **Alarmas:** `clock.*`, para despertar al plugin a una hora.
- **Llamadas de la 1.0 que crecen:** `network.fetch` envía y recibe archivos y formularios, `ui.save` guarda más tipos y libros de Excel, `processes.run` admite datos, salida y carpeta, y `tasks.list` y `links.getNetwork`, filtros.
- **Y además:** `texts.draw`, `activity.get`, `device.record`, `network.askSite`, `network.signIn` y `processes.keep`.

### Reemplazos

Lo de la izquierda sigue funcionando en todas las versiones 1 de Tisty y no existirá en la 2. `npm run check` indica qué usa tu plugin, y [Pasar de la API 1.0 a la 1.1](actualizar.md#pasar-de-la-api-10-a-la-11) explica cómo cambiarlo.

<!-- reference:replaced -->

Las tablas se ven en la [guía web](https://plugins.tisty.app/es/cambios) y se generan desde [`rules.json`](https://github.com/rgment-dev/Tisty/blob/main/npm/create-plugin/template/sdk/rules.json). En el repositorio, mira `deprecated` en ese archivo.

## 1.0.0

Primera versión pública de la API. Requiere Tisty 1.61.0 o posterior.
