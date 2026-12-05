# Purifex · Petición de diagnóstico (2026-12-04)

> Escrito por Sonnet para que Opus diagnostique. El autor probó la primera versión publicada y el
> recorrido principal falló varias veces; además dice que «Purifex mata la PC».

## Qué se te pide

1. **Diagnosticar** el rendimiento: qué puede dejar la PC inutilizable, con medidas propias.
2. **Revisar lo que borra** y el recorrido de desinstalación de punta a punta (`RELEASE_PLAN.md`,
   R2), que no se hizo antes de publicar.
3. Revisar los cuatro arreglos sin publicar y decir si se publica la **0.1.1**.
4. Entregar un **diagnóstico y un plan por prioridad** en `docs/`, sin cambiar código todavía.

## Cómo trabajar

- Primero solo lectura. **No desinstales, no limpies, no vacíes la cuarentena ni cambies nada del
  equipo** sin permiso del autor. La cuarentena borra para siempre a los 7 días: no ejecutes
  `apps quarantine` (suelta lo caducado) ni abras la ventana sin saber que también lo hace.
- **No compiles sin avisar** si el autor está usando el equipo: la verificación completa y la
  versión final (LTO, una unidad de código) ocupan los núcleos.
- Repositorio público: sin datos personales en documentos, tests ni commits.
- Lee `ARCHITECTURE.md`, `RELEASE_PLAN.md`, `BETTER_THAN_REVO_PLAN.md` y la skill `fexarium-rust`.

## Estado

- Publicada la **0.1.0** (etiqueta, release y catálogo de Fexarium), por decisión del autor y
  **antes** de R2 y R3.
- En local, **cuatro commits sin subir** sobre `origin/main`, con `tools/check.ps1` en verde:

| Commit | Qué arregla |
|---|---|
| `188d715` | Tras cerrar su consola no podía arrancar ningún programa (os error 50 o 6) |
| `7a080e9` | La desinstalación forzada bloqueaba la ventana; el aviso de restos no se podía cerrar |
| `5e23a02` | `msiexec /I{código}` abría el mantenimiento: ahora se ejecuta como `/X` |
| `50335a6` | Un resto que ya no existe al quitarlo se contaba como fallo |

## Lo que vio el autor

| Síntoma | Causa conocida | Estado |
|---|---|---|
| Ningún desinstalador arrancaba (Fex Sonda, App E, App C, App A) | Manejadores estándar de una consola ya cerrada; reproducido con un test (`apps/purifex/tests/own_console.rs`). Venía de U.1 | Arreglado. En la ventana funcionaron Fex Sonda, App C y App A; **App E sin probar** |
| «Forzar» se congela, sin indicador | `force_uninstall` corría en el hilo de la ventana, punto de restauración incluido | Arreglado; **sin ver en la ventana** |
| «Buscar restos» no se va | El aviso no tenía cierre | Arreglado; el botón se vio solo en una imagen generada |
| App A abre el instalador | Orden de mantenimiento registrada | Arreglado; el autor lo desinstaló con la versión de entonces |
| «No se pudo quitar ningún resto: ya no existe» | El instalador seguía terminando | Arreglado; **sin ver en la ventana** |
| App B no se desinstala sin forzar | Su orden de desinstalación usa PowerShell con `&`, que `safe_command` rechaza (`app_cleanup/launcher.rs:24-40`) | **Abierto** |
| «Purifex mata mi PC» | **Desconocida** | **Abierto**, ver abajo |

Tras forzar App B quedó su carpeta `bin` en el `PATH` del usuario: un resto que no se propuso.
Tras App A quedó registrado, detenido, el controlador `AppANetAdp`; falta ver si se va al
reiniciar.

## Rendimiento

El autor aún **no ha dicho** cuándo ocurre (al desinstalar, al analizar el disco o siempre) ni si
se arrastra todo Windows o solo la ventana. Pregúntalo antes de concluir.

### Medido (2026-12-04, equipo de sobremesa de 12 hilos)

| Qué | Resultado |
|---|---|
| Ventana abierta en reposo, 10 s | 0 % de un núcleo, 0 MB de E/S, 21 MB privados |
| `apps` / `apps startup` / `apps junk` | 0,5 / 0,8 / 0,3 s; 0,2–0,3 s de CPU; 11–20 MB |
| `apps traces` de una app | 1,0 s; 1,4 s de CPU; 22 MB |
| `disk scan` de `C:` (antes de limpiar) | 87 s, unos 4,2 millones de archivos |
| Equipo con la ventana abierta | CPU 9 %, 3,6 GB de RAM libres |
| Eventos «punto de restauración creado» (8194) en una hora | 16 (no separados por programa; varios son de Purifex, también en intentos fallidos) |

**No medido:** la ventana mientras espera a un desinstalador, con el indicador girando (puerta D.6
de `BETTER_THAN_REVO_PLAN.md`); la CPU, memoria y E/S durante el análisis de disco desde la
ventana; el coste de un punto de restauración; una búsqueda de restos en frío o en modo avanzado.

### Hipótesis, sin comprobar

1. **Un punto de restauración por intento** de desinstalar (`cleaning/uninstalling.rs`, `asked`;
   `purifex-platform/src/restore_points.rs`): carga repetida del disco. Propuesta a evaluar: uno
   compartido por un rato, y ninguno si el desinstalador no puede arrancar.
2. **El análisis de disco** usa 8 hilos a prioridad normal (`platform/src/disk/walker.rs:18`).
   Además `DISK_CLEANER_PLAN.md` 1.6 dice que la ventana se traba durante el análisis.
3. **Trabajo en el hilo de la ventana.** En `core/apps.rs` siguen síncronos, entre otros, devolver
   restos, registrar de nuevo, devolver todo, vaciar la cuarentena, cerrar programas y borrar al
   reiniciar. Leer la lista de apps bloquea medio segundo (comentario de `core/watching.rs`), y en
   la espera a un desinstalador puede repetirse. Haz el inventario completo.
4. **Ajeno a Purifex:** durante las pruebas se compiló varias veces en el mismo equipo
   (verificación completa y versión final). Parte de la lentitud puede venir de ahí; no se midió.

## Dudas de seguridad para la revisión

- La cuarentena caducada se borra al leerla (`core/reading.rs`, `expire_quarantine`), también
  desde `apps quarantine`. ¿Se entiende en la interfaz?
- «Forzar» deja en manos del usuario quitar después carpetas grandes con datos (App B: 3,4 GB, un
  entorno que otras herramientas usan). ¿Avisa lo suficiente?
- Quitar la excepción de `&` para App B sin abrir la puerta a órdenes encadenadas: el registro lo
  puede escribir cualquier programa.
- La app de control «Fex Sonda Vecina» se intentó desinstalar 33 s después de Fex Sonda, en la
  misma ventana. Se preguntó al autor si pulsó él y **no ha contestado**. Descártalo como fallo de
  selección (M.0b) antes de nada.
- `safe_command` + `uninstall_command::that_removes`: revisa el cambio de `/I` a `/X`.

## Otros pendientes

- R3 de `RELEASE_PLAN.md`: punto de restauración, borrado al reiniciar, una entrada de `HKLM` en
  Arranque, limpieza del `Temp` real, y `purifexw.exe` desde el menú Inicio de Fexarium con
  «reiniciar como administrador».
- Que la ventana cierre en menos de 10 s con trabajo en marcha (lo exige Fexarium).
- La cabecera dice «Solo lectura» y «Estado general» promete que no se cambia nada, en una
  versión que desinstala y borra. Comprobar y corregir.
- MCP: sin probar desde un cliente real; el README no menciona las herramientas de drivers; no
  hay ninguna sobre apps.

## Lo que falló en el proceso

Se dijo que la versión estaba casi lista con pruebas automáticas, empaquetado e instalación en
verde, y **nadie había desinstalado una app desde la ventana**. Propón qué prueba de punta a punta
habría detenido la publicación y cómo dejarla como requisito.

## Qué entregar

Un `docs/DIAGNOSIS.md` con: causas del problema de rendimiento (medidas o marcadas como no
verificadas), hallazgos de la revisión ordenados por gravedad, recomendación sobre la 0.1.1 y
sobre dejar o quitar la 0.1.0 del catálogo, y tareas atómicas con su «hecho cuando».
