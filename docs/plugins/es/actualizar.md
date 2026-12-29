# Mantener el plugin al día

La API y Tisty comparten la versión principal. Un plugin creado para la API 1.1 funciona en Tisty 1.62 y en todas las versiones 1 posteriores.

## Compatibilidad

El manifiesto indica dos versiones:

| Campo | Significado |
| :-- | :-- |
| `api` | La versión de la API para la que se escribió el plugin |
| `tisty` | La primera versión de Tisty en la que funciona, como `>=1.62.0` |

| API | Primera versión de Tisty |
| :-- | :-- |
| 1.0 | 1.61.0 |
| 1.1 | 1.62.0 |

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

## Pasar de la API 1.0 a la 1.1

Un plugin de la API 1.0 sigue funcionando sin ningún cambio. Pásalo para usar lo nuevo:

1. Ejecuta `npm run update` y `npm run check`. La revisión nombra cada llamada y cada permiso reemplazados, y dice qué usar en su lugar. Son solo avisos: lo reemplazado funciona en todas las versiones 1.
2. Cambia las llamadas que quieras. [Cambios de la API](cambios.md) las muestra todas.
3. En `manifest.json`, escribe `"api": "1.1.0"` y `"tisty": ">=1.62.0"`. Si usas una llamada de la 1.1 y el manifiesto todavía dice 1.0, la revisión falla.
4. En `CHANGELOG.md`, di qué permisos son nuevos y para qué. Cada persona los revisa al actualizar.

Quien tenga Tisty 1.61 conserva la última versión del plugin que funciona ahí.
