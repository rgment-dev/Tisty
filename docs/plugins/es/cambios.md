# Cambios de la API

## 1.1.0

Requiere Tisty 1.61.0 o posterior. Un plugin creado para la 1.0.0 funciona sin cambios.

- El manifiesto admite `icon`, el icono del plugin.
- Una sección de un árbol y un documento enviado con `tree.show` pueden llevar `icon`.
- Iconos nuevos: `wand`, `hook`, `list-check`, `brain` y `shapes`.
- `ui.open` admite `history`, que abre las versiones anteriores de un documento.
- `docs.openLink` abre un enlace de un documento, justo después de un clic de la persona.
- `docs.listEntries` devuelve un documento por sus entradas: los días de un diario, las notas de la hoja de ideas o las secciones de cualquier otro.
- Llamadas nuevas: `agents.listDrafts` y `agents.resolveDraft`, para lo que propusieron los agentes y la persona todavía no responde.

## 1.0.0

Primera versión pública de la API. Requiere Tisty 1.61.0 o posterior.
