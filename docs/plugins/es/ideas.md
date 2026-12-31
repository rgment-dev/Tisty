# Ideas para empezar

La API son piezas sueltas. Cada una hace una cosa, tiene su propio permiso y funciona sin las demás, así que puedes combinarlas para algo que nadie pensó. Estas ideas muestran cómo se unen. No son una lista de lo que se puede hacer.

Varias de estas llamadas son de la API 1.1 y necesitan Tisty 1.62. La [referencia](api.md) dice desde qué versión existe cada una, y [Mantener el plugin al día](actualizar.md#pasar-de-la-api-10-a-la-11), cómo pasar un plugin de la 1.0.

## Con el código a la vista

Cada muestra es un plugin completo, con sus pruebas. Pide solo los permisos que usa y sigue funcionando si la persona retira uno opcional.

| Muestra | Piezas principales |
| :-- | :-- |
| [Tablero de tareas](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/task-board) | `watch("tasks.list")` → `tasks.update` → `tasks.close` |
| [Calendario](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/calendar) | `watch("tasks.list")` → `tasks.update` → `clock.set` → `notices.show` |
| [Recetario](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/recipe-book) | `docs.create` → `drafts.*` → `history.list` → `tasks.create` |
| [Notas de voz](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/voice-notes) | `places.ask` → `files.add` → `drafts.save` |
| [Espejo en carpeta](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/folder-mirror) | `places.ask` → `mirror.set` → `watch("mirror.list")` |
| [Bitácora de conversaciones](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/conversation-log) | `places.ask` → `mirror.set` → `mirror.shape` |
| [Conversación con un agente](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/agent-chat) | `talks.open` → `watch("talks.get")` → `talks.fill` |
| [Preguntar a un agente](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/ask-agent) | `talks.open` → `texts.draw` → `docs.create` |

Las dos que conversan con un agente necesitan `talks.*`, que [se activa aparte](que-quieres-hacer.md#conversar-con-un-agente).

## Para imaginar

| Idea | Piezas principales |
| :-- | :-- |
| Puente de notas: [edita tus documentos en otra aplicación](que-quieres-hacer.md#editar-tus-documentos-en-otra-aplicación) | `mirror.set` con `way: "both"` → `reviews.open` |
| Dos versiones: una al lado de la otra | `history.list` → `history.compare` → `history.restore` |
| Reglas para otro agente: tus reglas en la carpeta que él lee | `docs.create` → `mirror.set` |
| Hábitos y rachas | `tasks.close` → `activity.get` → `clock.set` |
| Álbum de fotos | `files.list` → `files.read` → `files.add` |
| Subrayados de tus libros | `places.ask` → `files.read` → `reviews.propose` |
| Mi blog | `share.create` → `network.fetch` |
| Enfoque: una tarea y un reloj | `tasks.get` → `clock.set` → `notices.show` |
| Metas de escritura | `activity.get` → `store.set` |

## De la idea al plugin

1. Escribe en una frase qué verá la persona.
2. Busca cada parte en [Qué quieres hacer](que-quieres-hacer.md) y anota la llamada y su permiso.
3. Decide qué permisos son obligatorios. Los demás van como opcionales.
4. [Crea el plugin](primer-plugin.md) con la primera parte y agrega las otras de a una.

Si te encuentras escribiendo código para comparar archivos, unir dos textos, volver a leer cada cierto tiempo o respaldar, busca la pieza: es trabajo de Tisty.
