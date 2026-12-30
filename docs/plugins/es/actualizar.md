# Mantener el plugin al día

La API y Tisty comparten la versión principal. Un plugin creado para la API 1.0 funciona en Tisty 1.61 y en todas las versiones 1 posteriores.

## Compatibilidad

El manifiesto indica dos versiones:

| Campo | Significado |
| :-- | :-- |
| `api` | La versión de la API para la que se escribió el plugin |
| `tisty` | La primera versión de Tisty en la que funciona, como `>=1.61.0` |

Dentro de una misma versión principal, no se elimina ni se restringe ninguna llamada. Lo que dejará de existir en la siguiente se anuncia antes: `npm run check` lo indica y dice qué usar en su lugar.

## Actualizar el SDK

La carpeta `sdk/` es de Tisty. Para obtener la última versión publicada:

```sh
npm run update
npm run check
```

Revisa los cambios antes de guardarlos en Git.

No modifiques los archivos de `sdk/`, porque la revisión del directorio rechaza un SDK modificado:

- Para agregar una función, crea un archivo en `src/` que la use.
- Para cambiar un estilo, escríbelo en tu propia hoja de estilos.

Si ya modificaste un archivo, la actualización se detiene. `npm run update -- --anyway` reemplaza esos archivos y descarta tus cambios.

## Pasar de la 1.0 a la 1.1

No es obligatorio: un plugin de la 1.0 funciona igual en Tisty 1.62. Pásalo si quieres usar algo nuevo.

1. Actualiza el SDK con `npm run update`.
2. En el manifiesto, escribe `"api": "1.1.0"` y `"tisty": ">=1.62.0"`.
3. Ejecuta `npm run check`. Indica cada llamada y cada permiso que tiene reemplazo.

| Si usabas | Ahora |
| :-- | :-- |
| `linked.ask`, `linked.list` y `linked.get` | `places.ask`, `files.list` y `files.read` |
| `linked.propose` | `mirror.set` |
| `block.hold` y `sheet.hold` | `drafts.hold` |
| La posición de una entrada, como `3.1`, para nombrarla | El id que trae cada entrada, que no cambia aunque cambie el documento |
| `events.changed` para volver a leer | `watch`, de `sdk/live.ts` |
| `agents.*` | Las piezas generales: `docs.*`, `mirror.*`, `reviews.*`, `history.*` y `activity.get` |

Las llamadas reemplazadas siguen respondiendo en todas las versiones 1. Como los permisos cambian, el plugin queda en pausa hasta que la persona acepte los nuevos.
