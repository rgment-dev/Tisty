# Cambios de la API

## 1.1.0

Requiere Tisty 1.61.0 o posterior. Un plugin creado para la 1.0.0 funciona sin cambios.

- El manifiesto admite `icon`, el icono del plugin.
- Una sección de un árbol y un documento enviado con `tree.show` pueden llevar `icon`.
- Iconos nuevos: `wand`, `hook`, `list-check`, `brain` y `shapes`.
- `ui.open` admite `history`, que abre las versiones anteriores de un documento.
- `docs.openLink` abre un enlace de un documento, justo después de un clic de la persona.
- Llamadas nuevas: `agents.listDrafts` y `agents.resolveDraft`, para lo que propusieron los agentes y la persona todavía no responde.
- Llamadas nuevas: `agents.getChanges` y `agents.resolveChange`, para el cambio de un agente y las palabras que la persona no aprobó.
- `agents.keep` admite `theirs`, que deja la skill que el agente ya tenía, y `tisty` ahora escribe sobre ella.
- `agents.check` entrega `hookAgents`, los agentes que admiten hooks.
- Una tarjeta indica en `shows` que dibuja el cambio que espera, y puede pedir `agents.getChanges` por adelantado.

## 1.0.0

Primera versión pública de la API. Requiere Tisty 1.61.0 o posterior.
