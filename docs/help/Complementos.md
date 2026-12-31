# Complementos

Un complemento agrega una función a Tisty, como el diario o el mapa de Brainsty.
Tisty trae cinco, ya encendidos. No tienes que hacer nada para usarlos.
Si uno no te sirve, lo eliminas. Tus tareas y documentos quedan como están.

## Los cinco que trae Tisty

| Complemento | Para qué sirve | Más |
| :-- | :-- | :-- |
| **Diario** | Escribir lo que pasó cada día, con notas cortas pegadas | [Diario](Documentos#diario) |
| **Ideas** | Guardar ideas sueltas en una hoja, hasta que alguna se vuelve tarea o va a un documento | [Ideas](Documentos#ideas) |
| **Brainsty** | Ver en un mapa cómo se enlazan tus tareas y documentos | [La red de Brainsty](Red-de-Brainsty) |
| **Diagramas** | Dibujar los diagramas de tus documentos y editarlos en su ventana | [Diagramas](Diagramas) |
| **Agentes** | Ordenar las reglas, skills y hooks de tus asistentes de IA | [Agentes](Carpeta-AGENTS) |

Tus tareas, tus documentos, la sincronización y la conexión de tu agente no son complementos: están siempre.

## Eliminar o volver a instalar uno de Tisty

**Configuración › Complementos** tiene dos zonas: arriba, **De la comunidad**; abajo, **Oficiales**, con una tarjeta para cada uno de los cinco. El sello azul junto a un nombre dice que lo hizo Tisty.

Los oficiales no tienen interruptor: si no usas uno, lo eliminas.

- **Eliminarlo**: abre el menú **«…»** de su tarjeta y elige **Eliminar**. Se borran sus archivos, sus permisos y lo que guardó en este equipo. Si guardó algo para tus otros equipos, Tisty te pregunta si borrarlo también ahí. No vuelve solo cuando actualizas Tisty.
- **Volver a instalarlo**: su tarjeta sigue entre los oficiales, atenuada. Presiona **Instalar**. No hace falta internet. Tisty te muestra lo que necesita y, aparte, lo opcional, sin marcar: marca lo que quieras darle y confirma con **Instalar**.
- **Si tenías uno apagado** de una versión anterior, sigue apagado en este equipo. Presiona **Encender** en su tarjeta y vuelve como lo dejaste, sin reiniciar. Después ya no se apaga.

## Instalar otros complementos

**Explorar complementos**, en **Configuración › Complementos**, abre el directorio de Tisty.

1. Presiona **Actualizar el directorio** para traer la lista. Solo se descarga cuando presionas ese botón.
2. Busca por nombre, palabra clave o autor, y abre uno para ver qué hace y qué pide.
3. Presiona **Elegir permisos**, revísalos y confirma la instalación.

El directorio muestra solo los de Tisty hasta que enciendas **Permitir complementos de la comunidad**, en **Configuración › Complementos**. Viene apagado.

Los complementos de la comunidad los hacen otras personas. Los del directorio pasaron una revisión automática y van firmados, para que nadie los cambie en el camino. Aun así pueden tener fallos: instala uno solo si confías en su autor. Cada uno que instalas tiene su tarjeta en **De la comunidad**, con su propio interruptor: apagado, sigue así aunque cierres Tisty o lo actualices. Si apagas el de **Permitir complementos de la comunidad**, todos se detienen y no se abren hasta que lo enciendas.

Con el interruptor encendido también puedes instalar uno que no está en el directorio, con **Instalar desde un archivo…**. Tisty no lo revisó.

¿Quieres crear uno? Empieza por la [guía para desarrolladores](https://plugins.tisty.app/es/). Con el interruptor encendido, **Lee la guía** la abre desde esa página.

El último paso de la bienvenida también te invita: **Crear el tuyo** abre la guía, y **Explorar complementos** abre el directorio, sin encender ni instalar nada por su cuenta. Los que hagan otras personas irán apareciendo en el directorio.

## Qué pasa con lo tuyo al eliminar uno

Tus tareas y documentos quedan como están. Esto es lo que cambia:

- **Tu diario y tus ideas** siguen en tu Biblioteca. Se abren y se editan como cualquier documento Markdown, y la captura rápida ya no ofrece ese modo.
- **Tus diagramas** se ven como un bloque de código dentro del documento. Al instalar **Diagramas** otra vez, vuelve el dibujo.
- **Los enlaces** entre tus tareas y documentos siguen funcionando. Sin **Brainsty** solo deja de verse el mapa.
- **Tus reglas, skills y hooks** siguen en su carpeta y se abren como cualquier documento, sin su tarjeta ni los botones de sincronizar. Tisty deja de escribir en los archivos de tus asistentes, que quedan como estaban. La conexión de tus asistentes con Tisty no cambia. Tampoco pueden proponerte cambios en esa carpeta; lo que ya te habían propuesto lo puedes aprobar o descartar.

Se pierde lo que el complemento guardaba aparte, como lo que escribiste en el **Diario** y todavía no enviaste. Si un complemento tenía texto que no guardaste en un documento, te espera en **Configuración › Complementos**, en **Textos de complementos que eliminaste**, hasta que lo borres.

> [!NOTE]
> Eliminar **Agentes** no quita tus hooks: tus asistentes los siguen ejecutando. Para detener uno, antes usa [**Quitarlo de los agentes**](Hooks-y-skills#registrar) en su página.
>
> Al instalar **Agentes** otra vez, Tisty vuelve a escribir donde quedó. Si mientras tanto cambiaste un archivo a mano, no lo reemplaza sin preguntarte.

## Los permisos

Un permiso dice qué puede hacer un complemento, como leer tus documentos o crear una tarea. Tisty lo comprueba cada vez.

Los cinco de Tisty vienen con todos sus permisos ya dados. Si eliminas uno y lo instalas otra vez, eliges de nuevo los opcionales.
Ninguno de los cinco pide conectarse a internet.

**Para verlos o retirarlos**

1. En **Configuración › Complementos**, abre el menú **«…»** de su tarjeta y elige **Configurar**.
2. En **Permisos dados** está cada uno, con su motivo y un interruptor.
3. Apaga el que quieras retirar. Vale desde ese momento.

- Los que dicen **Necesario** le hacen falta para funcionar. Si retiras uno, el complemento queda **En pausa** hasta que se lo devuelves en esa misma ventana, en **Necesita**.
- Los demás son opcionales: sin ellos funciona igual, con algo menos. Los que no le diste están en **También puedes darle**.
- Los **Delicados** no se dan al instalar. Lee qué puede pasar antes de encender uno.

Si un complemento necesita uno que no le diste, Tisty te avisa y te lleva a su configuración.

**Lo que te pregunta mientras lo usas**

- **Carpetas y archivos**: tú eliges cuáles. Una carpeta vale hasta que la retires; un archivo que abre una vez te lo pide cada vez.
- **Scripts que otros programas pueden ejecutar**: lees cada uno entero y lo apruebas una vez. Si cambia, Tisty te pregunta de nuevo.
- **Cambios que propone**: esperan en el documento, o en la carpeta donde iría uno nuevo. Ahí ves qué cambia y lo aceptas o lo descartas.

Las carpetas y los scripts están en esa misma ventana de **Configurar**, para retirarlos cuando quieras. Apagar un complemento de la comunidad no detiene por sí solo sus scripts: Tisty te pregunta si los detienes también.

**Si una versión nueva pide permisos nuevos**

Si alguno le hace falta para funcionar, su tarjeta dice **En pausa** y el complemento no se abre hasta que respondas.
Mientras tanto, Tisty hace lo mismo sin él.
Presiona **Ver qué pide**, en esa tarjeta: verás primero lo nuevo y, debajo, los permisos que ya tiene. Marca lo opcional que quieras darle y presiona **Actualizar**.
Si todo lo nuevo es opcional, no queda en pausa: llega apagado, y te lo pide cuando lo necesite.
Si la versión nueva solo deja de pedir algo, Tisty no te pregunta.
Tampoco te pregunta la primera vez que un instalador trae uno de los cinco de Tisty que ya tenías: lo nuevo llega dado, solo esa vez, y lo que habías apagado sigue apagado.

## Si uno se detiene

Si un complemento deja de responder, Tisty lo apaga y sigue funcionando sin él.

- Su tarjeta dice **Detenido** · «Dejó de responder y Tisty lo apagó.».
- Si lo tenías a la vista, un aviso abajo a la derecha te lo dice, por ejemplo **Brainsty se cerró**.
- Para abrirlo otra vez, presiona **Volver a encender**, en su tarjeta o en ese aviso. Uno de la comunidad se abre con su interruptor.

En un Mac, uno que se queda trabado puede trabar también la ventana de Tisty. Si pasa, sal con **⌘Q**, que ahí tarda unos segundos, y abre Tisty otra vez. El botón rojo también responde, pero solo esconde la ventana si elegiste dejar Tisty en la barra de menús. Si pasa dos veces seguidas, Tisty se abre sin ningún complemento y un aviso dice **Los complementos están en pausa**: usa **Volver a cargarlos** para recuperarlos. Lo que tenías guardado no se pierde.

Lo que ya estaba guardado no cambia. Si tenías algo sin guardar en la ventana de un diagrama, la ventana te ofrece **Copiar**, y la principal de Tisty guarda otra copia hasta que la cierres. Solo se pierde el nombre que estabas escribiendo en ese momento.

Si Tisty no puede arrancar mientras carga uno, arranca sin él. Su tarjeta dice **Falló**. Si es de Tisty, presiona **Volver a encender**; si es de la comunidad, **Volver a cargarlos**, arriba en la página.

## No es el plugin de Tisty

El **plugin de Tisty** para Claude Code es otra cosa: se instala en tu agente, no en Tisty, y lo conecta. Lo cuenta [Con un plugin](Agentes-y-MCP#con-un-plugin).
