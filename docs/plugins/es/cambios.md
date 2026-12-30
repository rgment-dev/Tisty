# Cambios de la API

## 1.1.0

Requiere Tisty 1.62.0 o posterior. Un plugin de la 1.0 sigue funcionando sin cambios.

- **Carpetas y archivos:** `places.*`, `files.*` y `mirror.*`, en un sentido o en ambos.
- **Versiones y propuestas:** `history.*` y `reviews.*`, sobre cualquier documento.
- **Conversar con un agente:** `talks.*`, que se activa aparte del resto.
- **Actualizarse solo:** `live.*`, con `watch` en el SDK.
- **Tareas y documentos:** `tasks.update`, `tasks.close`, `docs.setFields`, `docs.move`, `docs.createFolder` y `drafts.*`.
- **Datos del plugin:** `store.*` puede guardarlos en una tarea, un documento o una carpeta con `of`, y llevarlos a los otros equipos de la persona con `sync`.
- **Y además:** `texts.draw`, `clock.*`, `activity.get`, `device.record`, `network.askSite`, `network.signIn` y `processes.keep`.

`agents.*`, `linked.*` y otras llamadas tienen reemplazo. [Pasar de la 1.0 a la 1.1](actualizar.md#pasar-de-la-10-a-la-11) dice cuál.

## 1.0.0

Primera versión pública de la API. Requiere Tisty 1.61.0 o posterior.
