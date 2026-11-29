# Purifex · Disco: qué lo ocupa, qué cambió y qué se puede limpiar (plan, 2026-11-28)

> Estado: **solo plan**, revisado el 2026-11-28 (ver «Revisión» al final). D1, D2 y D3 las aprobó
> el autor el 2026-11-28. Lo marcado «sin verificar» tiene una tarea de investigación antes del
> código.

## Cómo usar este plan (para quien lo ejecuta)

- Una tarea = un commit, con `tools/ship.ps1` y `tools/check.ps1` en verde. Mira el CI con `gh`.
- Código, tests y commits en inglés; este documento y los textos de la app, en español.
- Al acabar cada bloque: prueba real, resultado fechado al final de este documento y **pausa de
  revisión** con el autor.
- **El repositorio es público:** ni este documento, ni los tests, ni los commits llevan nombres de
  carpetas o proyectos personales. Los ejemplos son inventados.
- Ninguna tarea de los bloques 1 y 2 borra ni modifica nada fuera de la carpeta de datos de
  Purifex.

## Objetivo

Que cuando el disco se llene, Purifex conteste tres preguntas:

1. **¿Qué ocupa mi disco?** Carpetas y categorías, de mayor a menor, y qué parte no se pudo medir.
2. **¿Qué cambió?** Qué creció desde un análisis anterior.
3. **¿Qué puedo quitar?** Lo que se regenera, con cuánto libera y cuánto cuesta rehacerlo.

Y que la IA del usuario pueda preguntar lo mismo por MCP, sin poder cambiar nada.

## Decisiones tomadas

| # | Decisión | Motivo |
|---|---|---|
| D1 | La primera entrega es **ver y comparar** (bloques 1 y 2), con una página visible desde el principio | Sin saber qué ocupa el disco no se puede decidir qué limpiar; sin una foto anterior no se sabe qué creció |
| D2 | Lo regenerable de **categorías conocidas** se puede **borrar de forma definitiva**, con vista previa y confirmación. Nada viene marcado. Los archivos personales quedan fuera | La cuarentena está en el mismo disco: mover no libera espacio. Es una excepción aprobada a «todo se puede deshacer», solo para las categorías del bloque 3 |
| D3 | El MCP es de **solo lectura**: la IA explica y propone; el usuario limpia en Purifex | Un modelo no debe poder borrar. Las rutas que consulte llegan al proveedor del modelo, y hay que avisarlo |
| D4 | Se amplía el servidor `purifex mcp` que ya existe; no se crea otro | Una sola conexión que configurar |
| D5 | Sin administrador por defecto. Lo que no se puede leer **se dice**, no se estima ni se esconde | Las reglas de honestidad de la interfaz |

## Fuera de este plan

- Borrar documentos, videos, máquinas virtuales, imágenes ISO, juegos o instaladores: solo se
  muestran.
- Borrar puntos de restauración, el archivo de paginación, `WinSxS` o el almacén de controladores.
- Buscar archivos duplicados, comprimir o mover a otro disco.
- Nada que arranque con Windows ni vigile el disco en segundo plano.
- El bloque 8 de `FASE1_PLAN.md` (herramientas MCP de diagnóstico y sesiones): sigue pendiente y
  no depende de este plan.
- Leer la MFT de NTFS directamente (pide administrador). Se revisa solo si 1.6 no basta.
- El gestor de memoria de Fexarium: es otro proyecto.

## Punto de partida

### Lo que ya existe

| Pieza | Dónde | Para qué sirve aquí |
|---|---|---|
| Basura de Windows (5 tipos, a la cuarentena) | `domain/junk.rs`, `platform/junk.rs`, `app/cleaning/junk.rs` | Sigue igual; la página de disco enlaza a ella |
| Cuarentena y vaciado | `app/cleaning/` | No se usa en el bloque 3 (D2) |
| Trabajo en segundo plano consultado por la ventana | `app/offering.rs` | El patrón del análisis: hilo, canal, `poll` |
| Abrir una carpeta | puerto `FolderOpener` | «Abrir carpeta» en cada fila |
| Servidor MCP (3 herramientas de controladores) | `app/mcp.rs` | Se amplía en el bloque 5 |
| Registro de limpiezas | `domain/cleanup_log.rs` | Anota lo que borre el bloque 3 |

`domain/ports.rs` tiene 328 líneas y `app/mcp.rs` 327 (con tests): los puertos de disco van en
`domain/disk/ports.rs`, reexportados desde `ports`, y el MCP se divide antes de crecer (5.1).

### Caso real (medido el 2026-11-28 en el PC del autor, solo lectura)

El disco C: quedó con **3,8 GB libres** y 460,9 GB usados (1 GB = 2³⁰ bytes, como muestra
Windows). Un script recorrió 4 942 696 archivos en **526 s**, sumó **450,6 GB** y no pudo leer
**631 carpetas**. No siguió enlaces de carpetas ni contó archivos que solo están en la nube. Sumó
el tamaño lógico y **no descartó enlaces duros**.

| Categoría | GB | Qué hace Purifex |
|---|---|---|
| Carpetas `target` de Rust | 46,4 | Limpiar (bloque 3) |
| Caché de npm | 25,4 | Limpiar |
| Carpetas `node_modules` | 23,1 | Limpiar |
| Almacén y caché de pnpm | 22,0 | Limpiar lo que nadie usa |
| Caché de uv | 10,7 | Limpiar |
| Máquinas virtuales | 64,5 | Solo mostrar |
| Un juego instalado y sus datos | 54,5 | Solo mostrar |
| Emulador de Android | 10,3 | Solo mostrar |

- No se encontró un archivo o registro disparado. **La causa del llenado no está demostrada:** no
  había una medida anterior. Es lo que resuelve el bloque 2.
- En 3 días se habían creado o modificado unos 24 GB y en 14 días unos 104 GB (45 de un juego).
  **No es crecimiento:** incluye archivos reescritos. Purifex no debe presentarlo como tal.
- Windows registró que borraba copias de instantáneas antiguas por llegar a su límite (evento
  `Volsnap` 33). Su tamaño no se pudo medir sin administrador.
- Los 10,3 GB de diferencia son el **mínimo** sin explicar: si hay enlaces duros contados dos
  veces (pnpm, uv, `WinSxS`; sin verificar), la diferencia real es mayor.
- La carpeta de datos de Purifex (`%LOCALAPPDATA%\Purifex`) ocupa unos **504 MB**, casi todo
  `edge-profile` (499 MB); la cuarentena, 5 MB. La página tiene que mostrar también lo que ocupa
  el propio Purifex (1.5).

## Conceptos nuevos (en `domain/disk/`)

| Tipo | Es |
|---|---|
| `ScanTree` | El resultado de un análisis: carpetas con bytes **en disco** y número de archivos. Lo pequeño se suma a su carpeta padre |
| `Coverage` | Usado según el volumen, bytes medidos, diferencia **sin explicar**, carpetas ilegibles, enlaces no seguidos, archivos solo en la nube y si fue como administrador |
| `Category` | Qué es una carpeta (compilación de Rust, caché de npm, máquina virtual…) y su clase: `Regenerable`, `Yours`, `Windows` o `Unknown` |
| `Snapshot` | Una `ScanTree` recortada, con fecha, volumen y `Coverage` |
| `Change` | Lo que creció, apareció, encogió o desapareció entre dos fotos |
| `Cleanable` | Algo regenerable con su prueba, sus bytes, el coste de rehacerlo y cómo se limpia |

Puertos nuevos: `DiskWalker` (recorre, informa del avance y se puede cancelar), `Volumes` (tamaño
y espacio libre), `DiskSnapshots` (guardar, listar y leer fotos) y, en el bloque 3,
`CacheCleaner`.

---

## Bloque 1 · ¿Qué ocupa mi disco?

### 1.1 Probar cómo recorrer el disco (investigación, antes del código)
1. `crates/purifex-platform/examples/disk_probe.rs`, solo lectura. Recorre una raíz dada por
   argumento e imprime solo totales y tiempos.
2. Comparar dos formas: (a) `std::fs`; (b) abrir cada carpeta y pedir sus entradas con
   `GetFileInformationByHandleEx` y `FileIdBothDirectoryInfo`, que **según la documentación** da
   por entrada el tamaño asignado, los atributos y el identificador del archivo sin abrirlo (sin
   verificar en este PC).
3. Comprobar en una carpeta de prueba: un archivo con dos enlaces duros, uno disperso, uno
   comprimido, un enlace de carpeta (junction) y una ruta de más de 260 caracteres.
4. Medir en C:, en frío y en caliente: segundos, memoria máxima, con 1, 4 y 8 hilos, y lo que
   cuesta recordar los identificadores para contar cada archivo una vez.
5. **Contar una vez los enlaces duros cuesta memoria.** `FILE_ID_BOTH_DIR_INFO` trae el
   identificador del archivo, pero **no** cuántos enlaces tiene (según la documentación; sin
   verificar). Como no se sabe de antemano cuáles se repiten, hay que recordar el identificador
   de **todos** los archivos del volumen: unos 5 millones en este PC. Medir dos formas: un
   `HashSet<u64>` mientras se recorre, y un `Vec<u64>` que se ordena al final y se recorre una vez
   (unos 40 MB). Las dos, por volumen: el mismo número en otro disco es otro archivo.

**Hecho cuando:** este documento tiene la tabla de cifras, la forma elegida y la **meta de tiempo**
de 1.6. **Puertas:** si (b) no da identificadores fiables, o si contar cada archivo una vez pasa de
**200 MB** de memoria máxima en C:, tarea nueva antes de seguir.

#### Resultado de 1.1 (2026-11-28, sin administrador)

**Carpeta de prueba:**

- Los dos nombres de un enlace duro traen el mismo identificador. La junction no se siguió y la
  ruta de 437 caracteres se recorrió.
- En el archivo disperso y en los de compresión NTFS, el tamaño asignado de la entrada coincide
  con `GetCompressedFileSizeW`.
- **Compresión WOF:** la entrada dice 0 y la consulta por archivo da 274 432 bytes.
- **Enlaces duros:** la entrada de un nombre puede estar atrasada. Tras ampliar el archivo, un
  nombre daba 2 101 248 bytes y el otro 4 096, hasta que se abrió el segundo.

**C: completo** (unos 4,86 millones de archivos, 828 709 carpetas, 590 ilegibles, 32 080 enlaces
no seguidos, ningún archivo solo en la nube). Una pasada por fila, en este orden:

| Forma | Hilos | Identificadores | Segundos | Memoria privada máxima |
|---|---|---|---|---|
| (b) | 8 | no se recuerdan | 126,8 | 28 MiB |
| (b) | 1 | no se recuerdan | 251,3 | 22 MiB |
| (b) | 4 | no se recuerdan | 105,4 | 25 MiB |
| (b) | 8 | no se recuerdan | 58,7 | 30 MiB |
| (a) `std::fs`, sin tamaño en disco | 8 | no tiene | 55,0 | 18 MiB |
| (b) | 8 | `HashSet` | 60,1 | 132 MiB |
| (b) | 8 | `Vec` (solo cuenta repetidos, no sus bytes) | 53,4 | 117 MiB |
| (b) | 8 | `Vec` con bytes y carpeta (`records`) | 60,9 | 311 MiB |
| (b) | 8 | `HashSet` y consulta de los archivos con 0 | 59,1 | 130 MiB |

- **En disco:** 421,89 GiB antes de descontar. Hay 728 524 nombres repetidos, **29,93 GiB**.
  La consulta de los 1 404 archivos con contenido y 0 asignado añade **0,29 GiB**.
- **Sin explicar:** 430,18 GiB usados según el volumen, 392,25 GiB medidos, **37,9 GiB** sin
  explicar. Esta prueba no dice qué son.
- **Entradas atrasadas:** en 4 592 repeticiones los dos nombres dan tamaños distintos. Contar
  uno u otro cambió el total repetido en 0,01 GiB.
- **En frío: no medido.** El PC no se reinició antes de la primera pasada; sus 126,8 s pudieron
  tener parte de la caché. No sirve como cifra en frío.

**Forma elegida:** (b), 8 hilos, `HashSet<u64>` por volumen (cumple la puerta de 200 MB) y
consulta por archivo cuando una entrada con 4 096 bytes o más dice 0 en disco. `records` pasa de
la puerta. Para saber a qué carpeta restar un repetido no hace falta: con el `HashSet`, los bytes
cuentan en la primera carpeta que llega. Con varios hilos, esa carpeta **puede cambiar entre
análisis**; 1.2 o 2.2 tienen que resolverlo antes de comparar fotos.

**Meta de tiempo para 1.6:** analizar este C: sin administrador en **90 s o menos** con la caché
caliente. En frío no hay meta hasta medirlo.

### 1.2 Dominio: el árbol y su cobertura
1. `domain/disk/{mod,tree,coverage,ports}.rs`: `ScanTree`, `Coverage`, y los puertos `DiskWalker`
   y `Volumes`.
2. Reglas puras: sumar de abajo arriba; recortar lo menor de un umbral (64 MB, constante) dentro
   del padre sin perder bytes; ordenar por tamaño; `sin explicar = usado − medido`, que puede ser
   negativo y entonces se muestra así.

**Hecho cuando:** tests con árboles inventados: la suma no cambia al recortar, y la cobertura da
la diferencia correcta.

**Hecha (2026-11-28).** «Las 20 mayores» son 20 **partes que no comparten ningún byte**: una
carpeta con más de 1/20 del total se abre en sus subcarpetas, y lo que le queda fuera de ellas es
una parte aparte («archivos sueltos y carpetas pequeñas»). Una lista de carpetas anidadas
repetiría el mismo espacio varias veces.

### 1.3 Adaptador, consola y página mínima (primera entrega visible)
1. `platform/disk/walker.rs` con la forma elegida en 1.1: no sigue enlaces de carpetas, cuenta una
   vez cada archivo, usa el tamaño en disco, salta lo que solo está en la nube sin descargarlo y
   anota cada carpeta ilegible.
2. `app/disk/scan.rs`: el servicio, en su hilo, con avance y cancelación (patrón de `Offering`).
3. `purifex disk scan [--root C:\] [--json]`.
4. **Página mínima**, para que el autor juzgue lo que ve desde la primera tarea con código:
   `Page::Disk` en la barra lateral y `ui/disk_page.rs` con el botón «Analizar disco», el avance
   (archivos y GB leídos, tiempo transcurrido) y, al terminar, el usado, el libre, las 20 carpetas
   mayores y la línea «X GB sin explicar · N carpetas sin permiso». No analiza al abrirse.

**Hecho cuando:** un test real sobre una carpeta temporal con los casos de 1.1.3 da los bytes
esperados; en C: la consola muestra total, 20 carpetas mayores, sin explicar e ilegibles; y la
página muestra lo mismo (captura con `ui_states disk`).

**Hecha (2026-11-28).** Test real con enlace duro, disperso, compresión NTFS y WOF, junction y
ruta de más de 300 caracteres: bytes exactos. En C: sin administrador, versión final: 4 135 940
archivos, 393,99 GiB medidos, 29,38 GiB sin explicar y 590 carpetas sin leer, iguales en dos
pasadas seguidas.

| Pasada | Segundos | Conjunto de trabajo máximo | Memoria privada máxima |
|---|---|---|---|
| Justo después de compilar (con las líneas de avance) | 104,2 | 205 MiB | 216 MiB |
| Siguiente | 76,5 | 200 MiB | 216 MiB |
| Siguiente | 64,7 | 185 MiB | 197 MiB |

- La meta de 90 s se cumple en las dos pasadas seguidas; la de después de compilar no la cumple.
- La memoria es la del **análisis entero** (identificadores y carpetas). La puerta de 200 MB de
  1.1 era solo para contar una vez cada archivo (132 MiB en la sonda). 1.6 tiene que decidir un
  límite para el total.
- Capturas de la página (sin preguntar, analizando y con resultado) revisadas; la del resultado
  usa datos inventados. El autor pulsó después el botón en la ventana real: funciona y tardó
  cerca de un minuto.
- **Corrección (en 1.4):** el test del lector que se subió con la 1.3 había perdido las barras de
  sus rutas: no creaba subcarpetas y la junction apuntaba a la raíz de la prueba. Pasaba, pero
  probaba menos de lo escrito arriba. Corregido, comprueba que las carpetas existen y sigue en
  verde sin cambiar el lector.
- «Cancelar» ya está (el servicio lo pedía); 1.4 lo daba por hacer.

### 1.4 La página «Disco» completa
1. Durante el análisis: carpeta actual, «Cancelar», y las carpetas mayores encontradas hasta
   ahora, marcadas como **parciales**. Sin porcentaje inventado (el total de archivos no se
   conoce).
2. Al terminar: barra de usado y libre, lista de carpetas que se puede abrir nivel a nivel, y
   «Abrir carpeta» en cada fila.
3. La caja de cobertura siempre a la vista, con la lista de carpetas sin permiso al pulsar.

**Hecho cuando:** capturas con `ui_states`, y durante un análisis real `tools/respond.ps1` no
muestra ninguna espera de más de 100 ms. La cifra va al commit.

**Estado (2026-11-28): hecho el código; falta una medida para cerrarla.**

- Mientras analiza: la carpeta leída y las 10 carpetas mayores hasta ahora (a dos niveles de la
  raíz, sin contar nada dos veces), marcadas «Parcial». Se refresca 4 veces por segundo.
- Al terminar: barra de usado y libre, «Lo que más ocupa» (con «Ver dentro») y «Por carpetas»
  (nivel a nivel, con vuelta atrás). «Abrir carpeta» solo abre carpetas del análisis en pantalla.
- Las carpetas sin leer se ven al pulsar: las primeras 200 y cuántas más hay; todas, en
  `purifex disk scan --json`.
- C: con el avance parcial, tres pasadas de consola: 96,1 s, 54,2 s y 66,1 s; hasta 217 MiB de
  memoria privada. Mismo margen que en 1.3.
- Capturas con `ui_states disk` (resultado, analizando, por carpetas y sin leer), con datos
  inventados.
- **`tools/respond.ps1` no pasa:** en 180 s con un análisis real, 5 esperas de más de 100 ms
  (1057, 565, 435, 353 y 341 ms), todas durante el análisis. En cada tramo de 5 s, el 99 % de las
  respuestas tardó menos de 6 ms. El autor usó la página y la vio bien.

**Dónde están las pausas** (registros temporales en la ventana, no subidos; una pasada por fila,
con el PC en uso):

| Versión de prueba | Pausas durante el análisis |
|---|---|
| 1.4 | 4, de 296 a 1637 ms, al **preparar** la imagen (175–178 elementos) |
| 1.4, midiendo cada texto | 4, de 325 a 1281 ms: casi todo, **medir la línea del contador** |
| El contador sin medirlo | Pasan a medir los **tamaños que cambian** (395–1364 ms) y a **dibujar y presentar** (143–723 ms) |
| Contador y tamaños en la otra letra y sin medir | Ninguna al preparar; 5 al **dibujar y presentar** (185–1543 ms) |

- Quitar mediciones y cambiar de letra **solo mueve la pausa**: ese cambio se deshizo.
- Consultar el avance no llegó a 60 ms en ninguna pasada durante un análisis.
- **Causa: no demostrada.** Sin separar dentro de «dibujar y presentar» (componer textos,
  Direct2D, presentar) no se sabe qué espera. Que sea la carga del análisis sobre el PC es una
  hipótesis.
- **Para 1.6, sin probar:** comparar con 4 hilos o con los hilos en prioridad baja (en 1.1, 4
  hilos tardaron 105 s y 8, 59 s); si no basta, dibujar fuera del hilo que atiende la ventana.

**1.4 cerrada con una excepción que el autor aceptó (2026-11-28):** usó la página durante los
análisis y las pausas no le afectaron. **No cumple** la meta de 100 ms; se puede mejorar en 1.6.

**Nuevo orden, aprobado por el autor (2026-11-28):** primero que su IA pueda decir qué se podría
quitar. 1.5 (categorías) → 2.1 (guardar el análisis) → 5.1 y 5.2 (MCP) → 5.3 (guía y prueba
real). Después, 2.2, 2.3, el bloque 3 y 1.6. El MCP sigue siendo de solo lectura.

### 1.5 Categorías
1. `domain/disk/category.rs`: las reglas como **datos** (nombre, pruebas vecinas o lugar conocido,
   clase, texto de «qué es»). Los lugares llegan como parámetro; el dominio no lee variables de
   entorno.
2. Una carpeta solo es de una categoría **con prueba**: `target` exige `Cargo.toml` al lado y
   `CACHEDIR.TAG` dentro; `node_modules`, `package.json` al lado. El nombre solo no basta.
3. En la página: pestaña «Por categoría», con la suma sin contar dos veces lo anidado (un
   `node_modules` dentro de otro es uno).
4. Una categoría «Datos de Purifex» (su carpeta de datos, que llega como parámetro), con su
   desglose: perfil de Edge, cuarentena, fotos del disco y registros. Clase `Unknown` hasta que
   se decida qué parte se puede limpiar; aquí solo se muestra.

**Hecho cuando:** tests de cada regla, con su parecido que **no** debe coincidir.

**Hecha (2026-11-28).** 13 categorías en `domain/disk/category/`. En C: (solo lectura, GiB):
máquinas virtuales 64,5 · juegos 54,6 · `node_modules` 26,0 (232 carpetas) · caché de npm 25,6 ·
compilaciones de Rust 14,1 (4) · pnpm 13,0 · uv 10,6 · emuladores de Android 10,3 · descargas 9,8
· WinSxS 9,0 · Gradle 8,6 · registro de Cargo 0,6 · datos de Purifex 0,5. La pasada tardó 92,7 s
(justo después de compilar), con 205 MiB de memoria privada.

- `pnpm` y `uv` cuentan solo su almacén y su caché: al lado hay programas y versiones de Python.
- Solo el perfil de quien analiza: los lugares conocidos de otras personas no se clasifican.
- Los bytes de un archivo con varios nombres cuentan en una sola categoría o carpeta, que puede
  cambiar entre análisis (ver 2.2).

### 1.6 Que sea rápido y completo
0. Cerrar la medida pendiente de 1.4: ninguna espera de más de 100 ms durante un análisis (ver
   «Dónde están las pausas»).
1. Ajustar hilos, memoria y recorte hasta la meta fijada en 1.1.
2. Medir con y sin administrador y anotar cuánto baja «sin explicar».
3. Instantáneas de volumen: solo como administrador, leer su tamaño (candidato:
   `Win32_ShadowStorage`; sin verificar). Si no se puede, se dice «no medido».

**Hecho cuando:** el caso real se repite: las categorías de «Punto de partida» aparecen, los
totales se explican (enlaces duros incluidos) y el tiempo cumple la meta. Pausa de revisión.

---

## Bloque 2 · ¿Qué cambió?

### 2.1 Guardar fotos
1. Puerto `DiskSnapshots`; adaptador en `%LOCALAPPDATA%\Purifex\disk\`, un archivo por foto, con
   número de versión del formato. Escribir en un temporal y renombrar.
2. Cada análisis **completo** guarda una foto; uno cancelado, no.
3. Retención: las 20 últimas. Medir cuánto ocupa una; la meta es menos de 5 MB.

**Hecho cuando:** ida y vuelta idéntica en test; una foto dañada o de versión desconocida se
ignora con aviso; el tamaño real está anotado.

**Hecha (2026-11-28).** `%LOCALAPPDATA%\Purifex\disk\scan-<segundos>.json`. Ida y vuelta
idéntica en test; una foto dañada o de otra versión se ignora con aviso en el registro; solo se
borran archivos con ese nombre; si guardar falla, el resultado se ve igual y lo dice. Los
análisis de una carpeta se guardan, pero «el último» es siempre uno del disco entero. Tamaño
real: ver la prueba de 5.2.

### 2.2 Comparar (puro)
1. `domain/disk/changes.rs`: dado antes y después, devolver las carpetas **más profundas que
   explican** cada cambio, no toda la cadena de padres.
2. Umbral: 100 MB (constante). Una carpeta recortada en una de las fotos se compara como «menos
   de 64 MB», sin inventar la cifra.
3. Solo se comparan fotos del **mismo volumen y la misma raíz** (`--root`): una foto de una
   carpeta frente a una de todo C: haría parecer «desaparecido» casi todo. Con otra raíz, la orden
   y la pestaña lo dicen y no comparan. La foto guarda su raíz. Si la cobertura difiere (con y
   sin administrador, o más carpetas ilegibles), se avisa y esas carpetas no cuentan como
   «aparecidas».
4. Mostrar también el cambio de usado del volumen y qué parte **no** explican las carpetas.

**Hecho cuando:** tests: un archivo grande en lo hondo sale una vez; un archivo reescrito del
mismo tamaño no sale; la diferencia de cobertura se avisa; dos fotos de raíces distintas no se
comparan.

**Antes de comparar:** con varios hilos, la carpeta en la que cuenta un archivo con varios
nombres puede cambiar entre dos análisis (ver el resultado de 1.1). Sin resolverlo, la
comparación mostraría cambios que no ocurrieron. Primera tarea de 2.2, con su test.

### 2.3 Ver los cambios
1. `purifex disk changes [--from ID] [--to ID] [--json]` (por defecto, las dos últimas).
2. Pestaña «Qué cambió»: elegir la foto anterior; creció, apareció, encogió; fechas de ambas.
3. Con una sola foto: «Hace falta un segundo análisis para comparar».

**Hecho cuando:** en el PC real, crear un archivo de 500 MB en una carpeta de prueba entre dos
análisis lo muestra primero, con su carpeta. Pausa de revisión: **fin de la primera entrega**.

---

## Bloque 3 · Limpiar lo regenerable (D2)

**Reglas del bloque**, que cada tarea respeta:

- Lista fija de categorías. Una ruta escrita por el usuario o por la IA nunca se borra.
- Cada elemento enseña su prueba, sus bytes, cómo se rehace y si hace falta internet.
- **Nada viene marcado.** Una confirmación que dice «se borra de forma definitiva», con la lista.
- La prueba **se vuelve a comprobar justo antes** de borrar; si cambió, no se toca.
- No se sigue ningún enlace al borrar. No se borra una raíz de disco, de perfil ni de proyecto.
- Nunca como administrador. Los programas externos se ejecutan sin intérprete de órdenes, con
  argumentos fijos y la ruta completa del ejecutable; nunca uno que esté dentro de la carpeta
  analizada.
- Los tests destructivos, solo en carpetas temporales propias.
- Lo liberado se informa midiendo el **espacio libre antes y después**, junto a la estimación.

### 3.1 Dominio y vista previa
1. `domain/disk/cleanable.rs`: `Cleanable`, el método (`Tool` o `DeleteFolder`) y las reglas
   anteriores como funciones puras. Con enlaces duros la estimación dice «hasta X».
2. `purifex disk cleanable [--json]`: solo lectura.

**Hecho cuando:** la salida real lista las categorías regenerables con su prueba y no incluye
nada de las clases `Yours`, `Windows` o `Unknown` (test).

### 3.2 Compilaciones de Rust
1. Puerto `CacheCleaner`; usar `cargo clean --manifest-path …`. **Investigar antes** (sin
   verificar) qué borra con un `target` compartido o configurado en otro sitio: si puede salir de
   la carpeta mostrada, no se usa para ese caso.
2. Sin `cargo`, o si falla: se informa; no se borra la carpeta por otro camino sin preguntar.
3. Si hay una compilación en marcha en esa carpeta, se salta y se dice. **Investigar antes** cómo
   saberlo sin adivinar (candidato, sin verificar: el bloqueo que `cargo` toma sobre
   `target\<perfil>\.cargo-lock` mientras compila; comprobar si se puede abrir en exclusiva). Si no
   hay forma fiable, la confirmación pide cerrar las compilaciones abiertas y `cargo` informa del
   fallo si choca.
4. En la página: pestaña «Se puede limpiar», marcar, confirmar, avance por elemento y resultado.

**Hecho cuando:** test real con un proyecto temporal compilado: se limpia, el código queda
igual byte a byte y el resultado anota lo liberado en `cleanup.jsonl`.

### 3.3 Cachés de paquetes
1. npm, pnpm, uv y pip. Por cada una, **investigar primero** la orden vigente, cómo pregunta
   dónde está su caché y qué borra (candidatas, sin verificar: `npm cache clean --force`,
   `pnpm store prune`, `uv cache clean`, `pip cache purge`).
2. Mostrar que la limpieza afecta a **todos** los proyectos y que se volverá a descargar.

**Hecho cuando:** cada herramienta instalada se prueba apuntando su caché a una carpeta temporal;
la caché real no se toca en los tests.

### 3.4 `node_modules`
1. Sin orden propia: se borra la carpeta. Exige `package.json` y un archivo de bloqueo al lado
   (o en la raíz del espacio de trabajo); sin él, se muestra pero no se puede marcar.
2. Enseñar la última modificación del proyecto, para reconocer los abandonados.
3. Archivos en uso: se borra lo que se pueda y se dice qué quedó y por qué.

**Hecho cuando:** test con un enlace dentro de `node_modules` que apunta fuera: lo de fuera queda
intacto. Prueba real en un proyecto de ejemplo y pausa de revisión.

---

## Bloque 4 · Tus archivos grandes

### 4.1 Verlos
1. Durante el análisis, guardar los 100 archivos mayores de 500 MB.
2. Pestaña «Archivos grandes»: tamaño, fecha de modificación, tipo (disco virtual, imagen ISO,
   video, comprimido, otro) y «Abrir carpeta». **Sin botón de borrar** ni casillas.
3. No decir que algo «no se usa»: la fecha de modificación no es la de último uso.

**Hecho cuando:** la lista coincide con la del caso real y un test comprueba que la página no
emite ninguna acción que borre.

---

## Bloque 5 · MCP de disco (D3, D4)

### 5.1 Dividir el servidor
1. `app/mcp/{mod,drivers,disk}.rs`: el protocolo en `mod`, cada grupo de herramientas en su
   archivo. Sin cambiar el comportamiento: los tests actuales pasan sin tocarlos.

**Hecho cuando:** `tools/list` da la misma salida byte a byte que antes.

### 5.2 Herramientas
Leen **fotos guardadas**: no lanzan análisis (tarda minutos) ni cambian nada.

| Herramienta | Entrada | Devuelve |
|---|---|---|
| `disk_overview` | — | Fecha de la última foto, usado, libre, cobertura, categorías y carpetas mayores |
| `disk_folder` | `path` | Las subcarpetas de esa ruta en la foto (no lee el disco) |
| `disk_changes` | `from?`, `to?` | Los cambios del bloque 2, con sus avisos |
| `disk_cleanable` | — | Lo regenerable de la foto, con su coste. Disponible cuando exista el bloque 3 |

1. Sin foto: decir que se ejecute `purifex disk scan` o «Analizar disco».
2. Respuestas cortas: como máximo 30 filas, con «y N más».
3. Los nombres de carpetas son **datos no fiables**: sin caracteres de control, máximo 260
   caracteres, y las instrucciones lo dicen.
4. Privacidad en `instructions` y en cada descripción: «las rutas, que pueden incluir nombres de
   proyectos y tu nombre de usuario, llegan al proveedor del modelo que uses».

**Hecho cuando:** test de que ninguna herramienta borra ni analiza; test de un nombre de carpeta
con saltos de línea y una orden dentro; y desde un cliente real, «¿por qué está lleno mi disco?»
se contesta con cifras de la foto.

**Hecha (2026-11-28), salvo la pregunta desde un cliente de IA real (5.3).** `disk_overview` y
`disk_folder`; `disk_changes` espera a 2.2 y `disk_cleanable` al bloque 3: mientras, las
categorías de `disk_overview` ya dicen de quién es cada cosa y qué cuesta quitarla. Con el
servidor real sobre C:: sin foto, dice cómo crearla; con foto, responde en 0,07 s (proceso
completo, 4 peticiones) y `disk_overview` ocupa 12,5 KB. La foto guardada ocupa 237 KB.

### 5.3 Documentar
1. `README.md`: la página, las órdenes `purifex disk …`, dónde se guardan las fotos, qué se borra
   sin vuelta atrás y cómo añadir el MCP.
2. `ARCHITECTURE.md`: «Estado».

**Hecho cuando:** siguiendo el README desde cero se conecta el MCP.

**Estado (2026-11-28):** README y `ARCHITECTURE.md` escritos. **Falta:** que el autor lo conecte
a su cliente siguiendo el README y haga la pregunta; cierra también el «hecho cuando» de 5.2.

---

## Orden y dependencias

1.1 → 1.2 → 1.3 → 1.4 → 1.5 → 1.6 → (pausa) → 2.1 → 2.2 → 2.3 → (pausa, primera entrega) →
3.1 → 3.2 → 3.3 → 3.4 → (pausa) → 4.1 → 5.1 → 5.2 → 5.3

- El camino más corto a algo útil es **1.1 → 1.3**: la consola y la página mínima ya dicen qué
  ocupa el disco.
- **Antes de 1.1, liberar espacio a mano** (fuera de Purifex): con 3,6 GB libres el 2026-11-28,
  compilar y probar puede llenar el disco. Lo decide y lo hace el autor.
- **Meta del 2026-11-28:** liberar espacio, 1.1, 1.2 y 1.3. Si sobra tiempo, 1.4. El plan
  completo son unas 3 a 5 sesiones (estimación, no medida).
- Los bloques 4 y 5 solo necesitan 1 y 2: se pueden adelantar si el autor lo pide
  (`disk_cleanable` espera al bloque 3).
- La tarea urgente **M.0b** de `BETTER_THAN_REVO_PLAN.md` (desinstalar otra app por parecido de
  nombre) sigue abierta. **Recomiendo hacerla antes de 1.1.** Decide el autor.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Borrar algo que no se regenera | Lista fija, prueba comprobada dos veces, nada marcado, sin seguir enlaces, tests en carpetas propias |
| `node_modules` o un entorno con cambios hechos a mano | Se avisa en la confirmación; sin archivo de bloqueo no se puede marcar |
| Los totales no cuadran con Windows | Tamaño en disco, enlaces duros una vez y «sin explicar» siempre visible |
| El análisis tarda minutos | Resultados parciales, cancelación y meta medida (1.1, 1.6) |
| Demasiada memoria con millones de archivos | Se mide en 1.1; recorte dentro del padre |
| Confundir «modificado» con «creció» | Solo se habla de crecimiento comparando dos fotos |
| La primera foto no explica el llenado ya ocurrido | Se dice: la comparación sirve desde la segunda |
| Ejecutar un programa suplantado | Ruta completa, sin intérprete, sin administrador, nunca desde la carpeta analizada |
| El MCP filtra rutas al proveedor del modelo | Aviso, solo lectura y solo lo que la foto guarda |
| Las fotos llenan el disco | Recorte, 20 como máximo, tamaño medido en 2.1 |

## Criterios de aceptación

- **A (automático):** en un árbol de prueba, el análisis suma exactamente lo esperado; la
  comparación señala lo añadido y nada más; la limpieza borra solo lo marcado y deja intacto el
  parecido sin prueba y lo que está tras un enlace.
- **B (caso real, solo lectura):** aparecen las categorías de «Punto de partida», la diferencia
  sin explicar se muestra y el tiempo cumple la meta.
- **C (seguridad):** los bloques 1, 2, 4 y 5 no tienen camino de borrado; los tests destructivos
  usan solo carpetas temporales.

## Revisión (2026-11-28, Opus)

Veredicto: el plan es correcto en el fondo (lista fija, nada marcado, honestidad sobre lo no
medido, MCP de solo lectura, sin datos personales). Se ajustó en cinco puntos:

1. **1.1:** contar una vez los enlaces duros exige recordar el identificador de todos los
   archivos, porque la lectura rápida de carpetas no da el número de enlaces. Nuevo paso 1.1.5 y
   puerta de 200 MB de memoria.
2. **1.3:** la página mínima pasa a la 1.3; la 1.4 la completa. Así lo visible llega con la primera
   tarea de código, no después del núcleo.
3. **2.2:** solo se comparan fotos del mismo volumen **y la misma raíz**.
4. **3.2:** saber si hay una compilación en marcha necesita investigación antes del código.
5. **Punto de partida y 1.5:** la carpeta de datos de Purifex ocupa unos 504 MB (perfil de Edge) y
   se muestra como su propia categoría.

Fuera de este plan: **M.0b** de `BETTER_THAN_REVO_PLAN.md` está hecha (`21e6005`, 2026-11-28).
Lo que sigue del desinstalador está en «Para el 2026-11-29» de ese plan.
