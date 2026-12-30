# Cambios de la API

## 1.1.0

Requiere Tisty 1.62.0 o posterior, que por ahora es una candidata: [cómo probarla](actualizar.md#probar-la-api-11). Un plugin escrito para la API 1.0 sigue funcionando sin ningún cambio.

### Novedades

- **Enterarse de lo que cambia.** `live.watch` lee algo una vez y avisa al plugin cada vez que cambia. El SDK lo ofrece como [`watch`](sdk.md#livets).
- **Cambiar y completar tareas,** con un permiso para cada cosa.
- **Archivos y carpetas que elige la persona,** para leerlos, guardarlos en Tisty o sincronizarlos con documentos en un sentido o en ambos.
- **Historial** de un documento o un archivo, para guardar versiones, compararlas y restaurarlas.
- **Propuestas** que no escriben nada hasta que la persona decide.
- **Borradores** que Tisty guarda mientras la persona escribe.
- **Alarmas,** para despertar al plugin a una hora.
- **Conversaciones con un agente.** La persona aprueba cada mensaje antes de que se envíe.

### Reemplazos

Lo de la izquierda sigue funcionando en todas las versiones 1 de Tisty y no existirá en la 2. `npm run check` indica qué usa tu plugin.

<!-- reference:replaced -->

Las tablas se ven en la [guía web](https://plugins.tisty.app/es/cambios) y se generan desde [`rules.json`](https://github.com/rgment-dev/Tisty/blob/main/npm/create-plugin/template/sdk/rules.json). En el repositorio, mira `deprecated` en ese archivo.

## 1.0.0

Primera versión pública de la API. Requiere Tisty 1.61.0 o posterior.
