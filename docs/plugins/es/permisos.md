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

Algunos permisos solo se pueden pedir como opcionales, porque la persona debe decidirlos aparte: entre ellos, `docs.locked`, `notices.show`, `talks.send`, `device.record`, `secrets.pass` y `sends.confirmed`. La [lista de permisos](lista-de-permisos.md) indica cuáles.

Cada permiso abre una sola parte de la API y funciona sin los demás. Por ejemplo, sincronizar una carpeta no exige leer versiones anteriores.

Si una versión nueva pide otro permiso obligatorio, el plugin queda en pausa hasta que la persona responda. Uno opcional llega apagado, y el plugin lo pide con `permissions.ask` cuando va a usarlo.

### Permisos delicados

`mirror.obeyed`, `mirror.runnable`, `network.local`, `device.record`, `secrets.pass`, `sends.confirmed` y `talks.send` son los que más daño pueden hacer. La persona no los da al instalar: lee lo que puede pasar y los enciende en **Delicados**, en los ajustes del plugin. Pídelos como opcionales, y con `permissions.ask` cuando hagan falta.

## Niveles de riesgo

| Nivel | Qué permite | Ejemplos |
| :-- | :-- | :-- |
| **Mínimo** | Leer tareas y documentos, o agregar partes a la interfaz | `tasks.read`, `docs.read`, `ui.views` |
| **Medio** | Crear o modificar contenido, o copiar y guardar archivos | `tasks.change`, `docs.write`, `files.add` |
| **Riesgoso** | Conectarse a internet, leer documentos reservados o versiones anteriores, o traer archivos de una carpeta | `network.fetch`, `docs.private`, `history.read`, `mirror.in` |
| **Crítico** | Escribir archivos fuera de Tisty, conversar con un agente o ejecutar programas | `mirror.out`, `talks.open`, `processes.run` |

Para publicar en el directorio, un moderador aprueba la primera versión que pide un permiso riesgoso y todas las que piden uno crítico. Las [reglas](reglas.md#revisión) indican los demás casos. Si el plugin se instala desde una carpeta o un `.zip`, la persona los acepta uno por uno.

## Limitar el alcance

Algunos permisos llevan un campo que define su alcance. En unos es opcional y en otros es obligatorio.

| Campo | Limita el permiso a… | Permisos | Obligatorio |
| :-- | :-- | :-- | :-- |
| `list` | Una lista de tareas | `tasks.read`, `tasks.write`, `tasks.journal` | No |
| `folder` | Una carpeta de documentos | `docs.read`, `docs.write` | No |
| `hosts` | Los sitios indicados | `network.fetch` | Sí |
| `event` | Un tipo de cambio: `tasks`, `docs`, `links` o `sync` | `events.hear` | Sí |
| `kind` | Un tipo de documento | `docs.private`, `ui.sheets`, `ui.sheets-others` | Sí |

En `list` y `folder` se escribe un nombre propuesto, como `"folder": "Recetas"`, y la persona elige la lista o la carpeta real. Un alcance menor da más confianza a quien instala el plugin.

Para usar dos alcances del mismo permiso, declara el permiso dos veces. Por ejemplo, `events.hear` con `"event": "tasks"` y otra vez con `"event": "docs"`.

## Lo que elige la persona al usarlo

La carpeta, el archivo, el sitio y el agente no se escriben en el manifiesto. La persona los elige en una ventana de Tisty cuando hacen falta, y puede quitarlos en **Ajustes**. El plugin recibe un nombre para usarlos, nunca la ruta.

Si Tisty encuentra una clave o una contraseña en un archivo o en la respuesta de un agente, la entrega tapada e indica cuántas tapó en `veiled`. El archivo no se rechaza.

## Recomendaciones

- **Pide solo lo necesario.** `npm run check` rechaza un permiso que el plugin no usa.
- **Escribe un motivo concreto.** «Obtener el clima de hoy desde api.example.com», y no «Necesario para funcionar».
- **Usa permisos opcionales** para las funciones secundarias.
- **Consulta antes de ofrecer.** `permissions.check` dice qué le falta a una llamada sin hacerla: úsalo para no mostrar un botón que no va a funcionar.
- **Contempla el rechazo.** Explica a la persona qué función no está disponible y por qué. La excepción es `ui.open`: si se rechaza, ya le avisa Tisty.
