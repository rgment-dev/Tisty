# Permisos

Un permiso autoriza al plugin a leer datos o realizar una acción. El plugin declara los que necesita, y la persona decide cuáles autoriza. Puede retirarlos en cualquier momento.

## Cómo pedir un permiso

Declara cada permiso en `permissions`, dentro de `manifest.json`:

```json
"permissions": [
  {
    "id": "tasks.read",
    "required": true,
    "why": "Show your open tasks."
  },
  {
    "id": "network.fetch",
    "required": false,
    "hosts": ["api.example.com"],
    "why": "Get today's weather from api.example.com."
  }
]
```

| Campo | Descripción |
| :-- | :-- |
| `id` | El permiso que se pide. |
| `required` | Indica si el plugin lo necesita para funcionar. |
| `why` | El motivo, en un máximo de 200 caracteres. La persona lo lee antes de decidir. |

## Obligatorios y opcionales

| Tipo | Al instalar | Si la persona lo retira |
| :-- | :-- | :-- |
| **Obligatorio** | Sin él, el plugin no se instala. | El plugin queda en pausa. |
| **Opcional** | Aparece sin marcar. La persona elige si lo autoriza. | El plugin sigue funcionando, sin esa función. |

`docs.locked`, `notices.show` y `agents.sessions` solo se pueden pedir como opcionales.

Desde la API 1.1, `device.record`, `network.local`, `mirror.obeyed`, `mirror.runnable`, `secrets.pass` y `sends.confirmed` también se pueden pedir solo como opcionales. No se conceden al instalar: la persona activa cada uno en los ajustes del plugin, cuando el plugin lo usa.

Si una versión nueva pide otro permiso, la persona lo ve al presionar **Actualizar**, y la versión que tiene sigue funcionando hasta que responda. Sin aceptar uno obligatorio, la versión nueva no se instala. Uno opcional que deja sin marcar queda apagado, y Tisty lo pide cuando el plugin lo use.

## Niveles de riesgo

| Nivel | Qué permite | Ejemplos |
| :-- | :-- | :-- |
| **Mínimo** | Leer tareas y documentos, agregar partes a la interfaz o guardar versiones | `tasks.read`, `ui.views`, `history.keep` |
| **Medio** | Crear o modificar contenido, o abrir y guardar archivos que la persona elige | `docs.write`, `tasks.change`, `files.pick` |
| **Riesgoso** | Conectarse a internet, leer documentos reservados o leer una carpeta del equipo | `network.fetch`, `docs.private`, `files.read` |
| **Crítico** | Escribir archivos fuera de Tisty, modificar los agentes o ejecutar programas | `mirror.out`, `agents.write`, `processes.run` |

Para publicar en el directorio, un moderador aprueba la primera versión que pide un permiso riesgoso y todas las que piden uno crítico. Las [reglas](reglas.md#revisión) indican los demás casos. Si el plugin se instala desde una carpeta o un `.zip`, la persona los acepta uno por uno.

## Limitar el alcance

Algunos permisos llevan un campo que define su alcance. En unos es opcional y en otros es obligatorio.

| Campo | Limita el permiso a… | Permisos | Obligatorio |
| :-- | :-- | :-- | :-- |
| `list` | Una lista de tareas | `tasks.read`, `tasks.write`, `tasks.journal`, `tasks.change`, `tasks.close` | No |
| `folder` | Una carpeta de documentos | `docs.read`, `docs.write`, `docs.add`, `docs.organize`, `mirror.in`, `mirror.out`, `activity.read` y los de `history` y `reviews` | No |
| `hosts` | Los sitios indicados | `network.fetch` | Sí |
| `event` | Un tipo de cambio: `tasks`, `docs`, `links` o `sync`. Desde la API 1.1, también `mirrors` o `reviews` | `events.hear` | Sí |
| `kind` | Un tipo de documento | `docs.private`, `ui.sheets`, `ui.sheets-others` | Sí |
| `accounts` | Los [servicios](manifiesto.md#accounts) indicados | `network.signIn` | Sí |
| `programs` | Los programas indicados | `device.programs` | Sí |

En `list` y `folder` se escribe un nombre propuesto, como `"folder": "Recetas"`, y la persona elige la lista o la carpeta real. Pide una sola lista o carpeta si el plugin no necesita las demás.

Para usar dos alcances del mismo permiso, declara el permiso dos veces. Por ejemplo, `events.hear` con `"event": "tasks"` y otra vez con `"event": "docs"`.

Desde la API 1.1, `"event": "mirrors"` pide además `mirror.in`, `mirror.out`, `mirror.obeyed` o `mirror.runnable`, y avisa cuando cambia lo que devuelve `mirror.list`. `"event": "reviews"` pide `reviews.propose` o `reviews.read`, y avisa cuando cambia lo que devuelve `reviews.list`.

## Recomendaciones

- **Pide solo lo necesario.** `npm run check` rechaza un permiso que el plugin no usa.
- **Escribe un motivo concreto.** «Obtener el clima de hoy desde api.example.com», y no «Necesario para funcionar».
- **Usa permisos opcionales** para las funciones secundarias.
- **Si falta un permiso,** muestra qué función no está disponible y qué permiso la activa.
