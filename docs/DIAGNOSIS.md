# Purifex · Diagnóstico tras la 0.1.0 (2026-12-04)

> Respuesta a `DIAGNOSIS_REQUEST.md`. Escrito por Opus, solo lectura: no se cambió código ni nada
> del equipo. Cada afirmación dice si está **medida**, **leída en el código** o **sin verificar**.

## Lo que dijo el autor

- «Purifex mata la PC» pasa **al desinstalar**, y lo que se arrastra es **todo Windows** (no solo
  la ventana).
- La desinstalación de «Fex Sonda Vecina» la **pulsó el autor**: no es un fallo de selección
  (M.0b queda descartado como causa).
- Permitió compilar: `tools/check.ps1` en verde sobre `e3283f7` (804 tests, 0 fallos).

## 1. Rendimiento: por qué se arrastra Windows al desinstalar

### Causa principal: un punto de restauración (una instantánea VSS) por cada intento

**Medido en los registros de Windows:**

- `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore\SystemRestorePointCreationFrequency`
  vale **0** en este equipo. Sin ese valor Windows crea como mucho un punto cada 24 h y acepta
  el resto de peticiones sin hacer nada; con 0 **crea uno cada vez**. Purifex no escribe ese
  valor (buscado en el repositorio); lo puso otro programa o el autor. El código daba por hecho
  el límite (`safeguard.rs`: «crea como mucho uno cada 24 horas»).
- Entre 20:27 y 21:07, **15 puntos de Purifex** (eventos 8194) y uno más de `msiexec` para
  App A. Repartidos: App C 5 intentos (4 en 3 min), App A 3, Fex Sonda
  Vecina 2, Fex Sonda 2, App B, App D y App E 1. Muchos son **reintentos** de una app que
  no arrancó (os error 50/6, ya arreglado) o que abrió el mantenimiento (App A, ya arreglado).
- Cada punto es una instantánea de `C:`: del evento VSS 8231 (empieza) al 8194 (creado) pasan
  **2–5 s**. Durante la confirmación de una instantánea VSS congela las escrituras del volumen
  (*flush and hold*, hasta 10 s por diseño): cualquier programa que escriba en `C:` se para, y
  eso es lo que se ve como «todo Windows se traba». **Sin medir** la latencia de disco en ese
  momento (hace falta administrador; tarea P0.3).
- Después de cada punto, cada escritura en `C:` que pisa datos antiguos se copia antes al área de
  instantáneas (*copy-on-write*). Ese mismo día el área llegó a su límite: Volsnap 33 (borró la
  instantánea más antigua, 19:08 y 19:10) y Volsnap 36 (**anuló todas** las instantáneas de `C:`,
  19:18 y 19:51). Hay al menos 20 instantáneas montadas hoy (`HarddiskVolumeShadowCopy20`).

### Factor que lo agrava, ajeno a Purifex: compilar a la vez

**Medido por las fechas de los archivos y los commits:** la versión final se compiló a las 20:53
(LTO), `check.ps1` corrió antes de cada commit (20:30, 20:40, 20:52, 21:10) y Fex Sonda a las
20:44. Los puntos de 20:43–20:50 y 21:06 coinciden con esas compilaciones, que escriben GB en
`target/` sobre `C:` mientras hay una instantánea recién hecha: doble escritura y área de
instantáneas llena. Parte de la lentitud es esto. **Para medir de verdad hay que desinstalar sin
compilar al mismo tiempo** (P0.3).

### Otros costes del recorrido, menores

| Qué | Dónde | Estado |
|---|---|---|
| Desinstalar varias a la vez crea su punto **en el hilo de la ventana** (`begin_batch`) y cada app lee la lista entera y observa su carpeta allí mismo (`uninstall_app` → `Cleaning::uninstall`) | `core/batch.rs:67,85`, `services.rs:315-326` | Leído. La ventana se congela 3–5 s o más |
| La ventana repinta a ~60 fps mientras espera a un desinstalador (indicador girando, hasta 30 min) | `ui.rs:481`, `state.rs:174` | **Sin medir** (puerta D.6, `tools/respond.ps1 -Seconds 60`). Como mucho un núcleo: no explica que se trabe Windows |
| Si la clave propia de la app no se puede leer, la lista entera se lee cada 1,5 s; cada lectura bloquea la ventana ~0,5 s | `core/watching.rs:98-125` | Leído; medido 0,5 s por lectura (`apps`) |
| El desinstalador mismo: el de App A quita controladores de red (corta la red unos segundos); el de MSI crea **su propio** punto además del de Purifex | eventos 8194 de `msiexec` | Medido el punto doble; el corte de red sin medir |
| Búsqueda de restos | `app_cleanup/finder.rs` | Acotada: 1,0 s medido, tiempo límite para los accesos directos |

### Inventario: trabajo síncrono en el hilo de la ventana

Leído en `core/*.rs`. Lo marcado con ⚠ puede pasar de un segundo.

| Acción | Llamada | Coste |
|---|---|---|
| ⚠ Desinstalar las marcadas | `begin_batch` (punto de restauración), `uninstall_app` por app (lista + observar carpeta) | 3–5 s + 0,5 s por app |
| ⚠ Abrir la página Apps la primera vez | `expire_quarantine` **borra** lo caducado | Sin límite: hoy 3,4 GB y 6 899 archivos de App B, el 2026-12-11 |
| ⚠ Vaciar la cuarentena | `empty_quarantine(true)` | Sin límite |
| ⚠ Devolver restos / devolver todo | `restore_app_cleanup` (+ `restore_backup`) | Mueve carpetas y lanza `reg import` |
| Abrir la página Apps / volver a ella | `apps` (0,5 s), `startup_quick`, `install_logs`, `backups` | ~0,5–1 s medido por la CLI |
| Tras forzar | `forced_out` vacía la lista → se lee entera otra vez | 0,5 s |
| Terminar la preparación | `finish_uninstall`: anotar, `reg export` de la entrada, lanzar (o quitar la entrada al forzar) | Sin medir, pocos cientos de ms esperados |
| Esperando al desinstalador | `check_watch` cada 0,5 s (una clave); lista entera si no se puede | Ver arriba |
| Cerrar programas, borrar al reiniciar, registrar de nuevo, borrar una copia, quitar de Arranque, limpiar basura | `close_programs`, `delete_app_leftovers_at_reboot`, `restore_backup`, `delete_backup`, `remove_startup`, `junk_clean` | Sin medir; acotados salvo `junk_clean` |
| Al encontrar restos | `running_programs` (lista de procesos) | Barato |

## 2. Revisión de lo que borra (R2), por gravedad

### Graves

**G1 · Forzar App B metió en la cuarentena todo `%USERPROFILE%\.app-b` (3,68 GB) y se borra solo el
2026-12-11.** `cleanup.jsonl` seq 843: carpeta `registered_install`, `user_data: false`, en la
cuarentena (`quarantine\843`, 6 899 archivos). Es el entorno de App B (paquetes globales, caché),
no solo el programa: la «carpeta de instalación que registró la app» es la carpeta personal de la
herramienta. Se propuso marcada y como «no son datos del usuario». La primera lectura de la
cuarentena después del 2026-12-11 (abrir Apps o `apps quarantine`) la borra para siempre y en el
hilo de la ventana. **Decisión del autor, antes del 2026-12-11:** devolverla
(`purifex apps restore`) o dejar que se vaya. Ojo: Windows ya volvió a crear `.app-b\install`
(2 archivos), así que devolver puede chocar con lo que hay.

**G2 · Los desinstaladores de apps de un solo usuario se ejecutan como administrador.** Toda
desinstalación desde la ventana reinicia Purifex elevado (`uninstall_confirmed`) y lanza la orden
registrada con `cmd /C`. Las entradas de `HKCU\…\Uninstall` las puede escribir cualquier programa
del usuario sin permisos: Purifex las ejecuta con permisos que ese programa no tenía. El filtro de
`safe_command` impide encadenar órdenes, pero no que el ejecutable registrado sea cualquiera.
Windows (Configuración) las ejecuta como el usuario. Es anterior a estos commits.

**G3 · Un punto de restauración por intento** (sección 1). Cambia el sistema del usuario y lo
traba; los reintentos lo multiplican.

### Importantes

**I1 · La cabecera promete lo que no es.** «Solo lectura» en `shell.rs:75` y `shell.rs:301`, y
«Esta versión no cambia nada de tu sistema» en `overview_panels.rs:166` (y `overview_page.rs:170`),
en una versión que desinstala, quita al registro y borra para siempre a los 7 días. Rompe la regla
de honestidad de la interfaz.

**I2 · La caducidad borra sin que se vea venir.** Leer la cuarentena (también `apps quarantine`,
que parece de solo lectura) suelta lo caducado; se avisa **después**. Lo que dice la página
(«Se vacía sola a los 7 días») es cierto pero no nombra lo grande ni la fecha. Con G1 es un borrado
de 3,4 GB que el autor no pidió ese día.

**I3 · Forzar no avisa de lo que se llevará.** El aviso de forzar no dice que la carpeta registrada
se propondrá marcada ni su tamaño. Para una carpeta del perfil con varios GB debería salir
desmarcada y con la cifra.

**I4 · Forzar App B dejó `%USERPROFILE%\.app-b\bin` en el `PATH` del usuario** (comprobado) y no se
propuso como resto. Una entrada del `PATH` que apunta a una carpeta que se va es un resto claro.

**I5 · Cerrar la ventana con trabajo en marcha: sin probar** el límite de 10 s de Fexarium. Leído:
los hilos de fondo no se esperan al salir, así que cerrar es rápido, pero un punto de restauración
o un borrado a medias se corta sin anotar nada. El desinstalador sigue (el *job* no tiene
`KILL_ON_JOB_CLOSE`), bien.

### Menores

- `poll_preparing` decide «forzado» por `running == None` y no por `forced`
  (`core/preparing.rs:167-170`); hoy no se alcanza porque sin lanzador no se prepara, pero el dato
  correcto ya viaja en `Prepared`.
- El *job* se asigna después de `spawn`: un hijo creado en ese instante se escapa del seguimiento.
- `safe_command` rechaza `%`: una orden con `%ProgramFiles%` sin expandir no se puede lanzar.
- `AppANetAdp`: el servicio ya no está registrado (comprobado). Resuelto.

### Lo pedido sobre App B (`&`)

No hace falta abrir una excepción para `&`: el problema es pasar por `cmd`. Lanzar el programa
con `CreateProcess` (programa + argumentos, como Configuración) hace que `&` llegue como texto al
programa (PowerShell lo interpretará, como en Windows) sin que `cmd` encadene nada. Junto con G2
(las de `HKCU`, sin elevar) cierra las dos cosas.

### Permisos: la ventana se cierra y se abre, y aparece una consola negra

**Lo que vio el autor:** al desinstalar, la ventana se cierra y se vuelve a abrir, y durante menos
de un segundo se ve una ventana negra.

**Leído en el código:**

- Ninguno de los dos programas tiene manifiesto, así que Windows los arranca sin permisos.
  Al confirmar una desinstalación sin permisos, `uninstall_confirmed`
  (`core/preparing.rs`) llama a `restart_elevated`: Windows pide permiso, la ventana se cierra y
  se abre otra elevada con `ui --uninstall "<id>"`, que sigue sola (`resume_uninstall`). Lo mismo
  pasa al forzar una app de todo el equipo y con «Reiniciar como administrador». Desde ahí,
  esa ventana ya no se reinicia. Lo que se estaba viendo (desplazamiento, filtros) se pierde.
- El reinicio abre el mismo programa que corría (`current_exe()` en `elevation.rs`). Si era
  `purifex.exe`, que es de consola, Windows le crea una consola nueva y la muestra hasta que
  `close_own_console` (`program.rs:127`) la cierra: esa es la ventana negra. Los registros de
  Windows muestran que esta tarde se lanzó `…\Programs\Purifex\purifex.exe` y
  `target\release\purifex.exe`, no el acceso directo. Los procesos hijos (`cmd`, `reg`,
  `schtasks`) se lanzan con `CREATE_NO_WINDOW`, así que no son la causa (comprobado en todos los
  `Command::new` de producción).
- El acceso directo de Fexarium abre `purifexw.exe` (comprobado), que se reiniciaría a sí mismo
  sin consola. **Sin verificar** en la ventana: es R3.3.
- Este camino de reinicio por `purifex.exe` es también el que causó el fallo de los manejadores
  de la consola (`188d715`).

**Formas de tener permisos, valoradas:**

| Opción | A favor | En contra |
|---|---|---|
| 1. Clic derecho, «Ejecutar como administrador» | Ya funciona: con permisos desde el principio no hay reinicio ni consola | Hay que acordarse cada vez |
| 2. Manifiesto `requireAdministrator` solo en `purifexw.exe` (`purifex.exe` sigue sin pedir, por la comprobación `--version` de Fexarium y la terminal) | Poco trabajo (un `build.rs`); se acaban el reinicio y el parpadeo | El aviso de Windows sale en cada apertura, también para ver el disco; todo corre elevado, también las desinstalaciones de `HKCU` (G2 siempre); Windows no deja arrastrar archivos desde el Explorador a una ventana elevada |
| 3. Acceso directo de Fexarium marcado «como administrador» | Lo mismo que la 2, solo desde el acceso | Fexarium no lo soporta hoy en `fexarium.json`; sin ventaja sobre la 2 |
| 4. **Ventana sin permisos + auxiliar elevado** | La ventana nunca se reinicia; el aviso sale solo cuando se cambia algo del equipo; las apps de `HKCU` se desinstalan sin permisos (resuelve G2); encaja en la arquitectura (otro adaptador detrás de los mismos puertos) | Más trabajo: órdenes y resultados entre dos procesos; para no pedir permiso en cada desinstalación, el auxiliar vive lo que dure la sesión |
| No: tarea programada «con los privilegios más altos» para saltarse el aviso | — | Es el truco habitual para esquivar UAC; en un programa que borra es un agujero |

**Recomendación:** hoy, la opción 1. En la 0.1.1, que el reinicio abra siempre `purifexw.exe`
(P1.5). Después, la opción 4 (P2.7). Si se quiere algo intermedio rápido, la opción 2 sirve, pero
solo después de P2.1.

## 3. Los cuatro arreglos sin publicar

| Commit | Revisión | Veredicto |
|---|---|---|
| `188d715` consola | Correcto: tras `FreeConsole` vacía los tres manejadores estándar; tiene test de punta a punta (`own_console.rs`). Sin esto, **en la 0.1.0 ningún desinstalador arranca tras reiniciar como administrador** (el reinicio usa `purifex.exe`, de consola) | Bien |
| `7a080e9` forzar fuera del hilo | Correcto; mismo camino que desinstalar. Nota menor de `poll_preparing` arriba. Sin ver en la ventana | Bien, falta verlo |
| `5e23a02` `/I` → `/X` | Correcto y acotado: solo `msiexec` y solo si sigue un `{código}`; tests de ida y de no tocar. Se aplica después de `safe_command`, así que no abre nada nuevo | Bien |
| `50335a6` resto ya ido | Correcto: «ya no existe» al quitar no es un fallo | Bien, falta verlo |

## 4. Recomendación sobre las versiones

- **Quitar ya la 0.1.0 del catálogo de Fexarium.** Su recorrido principal no funciona (ningún
  desinstalador arranca tras pedir permisos) y crea un punto de restauración por intento.
- **No publicar la 0.1.1 solo con los cuatro arreglos.** Publicarla cuando lleve también P1.1
  (un punto por sesión), P1.2 (cabecera honesta), P1.3 (forzar no se lleva carpetas grandes
  marcadas), P1.4 (el `PATH`) y P1.5 (reinicio sin consola), y haya pasado la prueba de punta a punta de P0.4. Los cuatro commits pueden subirse a
  `main` ya: están en verde y no hay etiqueta.

## 5. Lo que falló en el proceso y la prueba que lo habría parado

Las pruebas automáticas usan dobles; el paquete se instaló y respondió a `--version`, pero
**nadie abrió `purifexw.exe` desde el menú Inicio y desinstaló una app**. Tres de los fallos
(consola, `/I`, punto por intento) solo se ven así.

Prueba que se exige antes de cada etiqueta (P0.4): con el paquete instalado por Fexarium, desde el
menú Inicio y sin compilar a la vez:

1. Abrir `purifexw.exe`, desinstalar Fex Sonda (pide permisos, reinicia, sigue solo) y quitar
   sus restos. Repetir con la copia forzada (`tools/sonda.ps1`).
2. Desinstalar una app MSI de prueba (Fex Sonda en MSI, o una real elegida por el autor).
3. Medir con `tools/respond.ps1` todo el recorrido.

Hecho cuando, en `docs/E2E_LOG.md`, hay una línea por versión con: commit, que las tres
terminaron sin error, **como mucho un punto de restauración de Purifex** en el registro de eventos,
ninguna pausa de la ventana de más de 200 ms y la CPU con el indicador girando. `RELEASE_PLAN.md`
añade el paso «R0: línea en `E2E_LOG.md` para este commit» antes de etiquetar.

## 6. Tareas por prioridad

### P0 · Antes de nada (el autor)

- **P0.1** Decidir sobre `.app-b` (G1). *Hecho cuando* se devolvió o el autor dijo que se vaya, antes
  del 2026-12-11.
- **P0.2** Quitar la 0.1.0 del catálogo. *Hecho cuando* Fexarium ya no la ofrece.
- **P0.3** Medir un punto de restauración sin compilar: como administrador, `typeperf` de
  `\PhysicalDisk(_Total)\Avg. Disk sec/Write` y `Current Disk Queue Length` cada 0,5 s mientras se
  crea **un** punto (crea un punto: lo autoriza el autor). Decidir si se devuelve
  `SystemRestorePointCreationFrequency` a su valor de Windows (borrar el valor). *Hecho cuando* la
  latencia está anotada aquí y la decisión tomada.
- **P0.4** Dejar la prueba de punta a punta como requisito (sección 5). *Hecho cuando*
  `RELEASE_PLAN.md` tiene R0 y `E2E_LOG.md` existe.

### P1 · Para la 0.1.1

- **P1.1** Un punto de restauración por sesión, no por intento: el primero se guarda con su hora y
  sirve para las siguientes desinstalaciones durante 30 min; un reintento de la misma app nunca
  pide otro. `begin_batch` lo pide fuera del hilo de la ventana. *Hecho cuando* un test con el
  doble de `RestorePoints` desinstala tres apps y reintenta una, y el doble recibió **una**
  petición; y en la prueba P0.4 el registro de eventos tiene un solo 8194 de Purifex.
- **P1.2** Cabecera y Estado general honestos (I1). *Hecho cuando* no queda «Solo lectura» ni
  «no cambia nada» y la captura de Inicio lo muestra.
- **P1.3** Forzar: la carpeta registrada que está en el perfil del usuario o pasa de 500 MB sale
  **desmarcada**, con su tamaño, y el aviso de forzar lo dice (I3). *Hecho cuando* un test con el
  caso de App B (carpeta `.app-b` de 3,6 GB) la propone desmarcada.
- **P1.4** Entradas del `PATH` del usuario y del sistema que apuntan dentro de la carpeta de la app
  como resto propuesto (I4). *Hecho cuando* el test con `…\.app-b\bin` en el `PATH` la propone y
  quitarla la guarda en la cuarentena y se puede devolver.
- **P1.5** El reinicio como administrador abre siempre `purifexw.exe`, de la misma carpeta que el
  programa que corre, aunque se empezara desde `purifex.exe`. *Hecho cuando* un test de
  `elevation.rs` comprueba que el programa elegido es `purifexw.exe` desde los dos, y en la prueba
  P0.4, empezando desde `purifex.exe`, no aparece ninguna consola.

### P2 · Siguiente

- **P2.1** Lanzar desinstaladores con `CreateProcess` sin `cmd`, y los de `HKCU` sin elevar (G2 y
  App B). *Hecho cuando* App B se desinstala sin forzar, un test prueba que `a & b` llega como un
  argumento, y una entrada de `HKCU` se lanza con el token sin elevar.
- **P2.2** Caducidad en un hilo y avisada antes: la página dice qué se soltará y cuándo, con
  tamaño; `apps quarantine` deja de borrar y lo hace `apps quarantine --expire` (I2). *Hecho
  cuando* leer la cuarentena no borra nada y un test lo comprueba.
- **P2.3** Sacar del hilo de la ventana lo marcado con ⚠ en el inventario. *Hecho cuando*
  `respond.ps1` no ve ninguna pausa de más de 200 ms al desinstalar varias, vaciar y devolver.
- **P2.4** Puerta D.6: CPU con el indicador girando 60 s. *Hecho cuando* está medida; si pasa del
  8 % de un núcleo, el indicador baja a 30 fps o se pinta solo su caja.
- **P2.5** Cerrar en menos de 10 s con trabajo en marcha sin dejar nada a medias sin anotar (I5).
  *Hecho cuando* hay una prueba que cierra durante la preparación y durante un borrado.
- **P2.6** `poll_preparing` decide por `forced` (menor). *Hecho cuando* el test cubre un forzado
  y uno normal sin lanzador.
- **P2.7** Ventana sin permisos y un auxiliar elevado para lo que cambia el equipo (opción 4 de
  «Permisos»): punto de restauración, copia del registro, quitar restos del sistema, quitar la
  entrada al forzar y desinstalar apps de `HKLM`. Primero un plan corto con el puerto y el
  protocolo entre procesos. *Hecho cuando* desinstalar una app de `HKLM` y una de `HKCU` no
  reinicia la ventana, la de `HKCU` no pide permiso, y en una sesión con varias desinstalaciones
  Windows pide permiso una sola vez.

### P3 · Pendientes que ya estaban

R3 de `RELEASE_PLAN.md` (borrado al reiniciar, `HKLM` en Arranque, `Temp` real, «reiniciar como
administrador» desde el menú Inicio), App E sin probar, MCP desde un cliente real y su README.

## 7. Estado de las tareas (2026-12-04, tras los arreglos)

Hecho y con tests, en commits locales. **Nada de esto se ha probado todavía en la ventana.**

| Tarea | Estado |
|---|---|
| P0.1 `.app-b` | Decidido por el autor: se deja ir |
| P0.2 Quitar la 0.1.0 del catálogo | Pendiente del autor |
| P0.3 Medir un punto de restauración | Pendiente del autor |
| P0.4 Prueba de punta a punta como requisito | Hecho (`RELEASE_PLAN.md` R0, `E2E_LOG.md`) |
| P1.1 Un punto cada 30 min; lote fuera del hilo | Hecho |
| P1.2 Cabecera honesta | Hecho |
| P1.3 Forzar deja desmarcada la carpeta grande o del perfil | Hecho. Matiz: `AppData` no cuenta como perfil (ahí se instalan programas); pesa la regla de los 500 MB |
| P1.4 `PATH` | Hecho; la vista previa en un equipo real propone la entrada que quedó |
| P1.5 Reinicio sin consola | Hecho |
| P2.1 Sin `cmd`; `HKCU` sin elevar | Hecho. **Sin verificar:** el lanzamiento desde una ventana elevada (hay un test `#[ignore]` en `as_the_person.rs` que necesita administrador). Un desinstalador de `HKCU` que exija administrador no se lanza: se dice |
| P2.2 Caducidad avisada; leer no borra | Hecho |
| P2.3 Fuera del hilo de la ventana | Parcial: desinstalar en lote, vaciar y caducar. **Siguen en el hilo** devolver restos y devolver todo |
| P2.4 CPU con el indicador girando | Pendiente: necesita la ventana esperando (paso 5 de `E2E_LOG.md`) |
| P2.5 Cerrar en menos de 10 s | Pendiente. El borrado a medias ya se reanuda al volver a abrir |
| P2.6 «Forzado» por lo pedido | Hecho |
| P2.7 Auxiliar elevado | Solo plan (`ELEVATED_HELPER_PLAN.md`) |

