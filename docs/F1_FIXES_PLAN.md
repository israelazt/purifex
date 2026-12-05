# Purifex · Lo que encontró la revisión de F1 (plan, 2026-12-05)

> Estado: **solo plan**. Lo ejecuta Sonnet, lo revisa Opus. Sale de la revisión de F1 de
> `FINISH_PLAN.md` (diff `40d741d..d69670a`); allí están las tareas F1.9–F1.16 en corto, y este
> documento dice cómo hacer cada una. **Una tarea, un commit**, con `tools/check.ps1` en verde,
> push y CI en verde antes de la siguiente. Al cerrar cada tarea, una línea en el «Registro» de
> `FINISH_PLAN.md`.

## Objetivo

Que el paquete que el autor instala en F3.1 no tenga ninguno de estos problemas: un historial
que dice que algo está en la cuarentena cuando ya se devolvió, una DLL que un Purifex con
permisos de administrador carga desde una carpeta que cualquier programa puede escribir, una
guarda que se esquiva sin querer y pruebas que pasan sin demostrar lo que dicen.

## Decisiones tomadas

| # | Decisión | Motivo |
|---|---|---|
| D1 | Lo devuelto después del límite de cierre se arregla **al arrancar** (mirando el disco), y además el hilo deja de empezar pasos nuevos cuando se cierra | Al salir el proceso, el hilo muere: no hay manera de anotar lo que haga después. Al arrancar sí se puede ver qué volvió a su sitio |
| D2 | Al arrancar solo se arreglan **carpetas y archivos** | Se devuelven con `rename`: si la copia ya no está en la cuarentena y hay algo en su sitio, volvió. Con una clave o una tarea la copia (`.reg`/`.xml`) sigue en la cuarentena después de importarla, así que no se puede saber. Para esas basta con no empezar pasos nuevos: como mucho queda uno a medias, y se anota en el log con su número |
| D3 | La guarda de lanzar programas pasa a ser una **lista de archivos permitidos**, como la de `unsafe` | Buscar formas concretas de escribirlo nunca termina: la revisión encontró seis maneras de esquivarla |
| D4 | La pregunta «¿esta acción cambia el equipo?» es un `match` **sin `_`** en `domain` | Así, una acción nueva no compila hasta que alguien decide si cambia el equipo |
| D5 | No se toca el borrado: sigue en el hilo de la ventana. F1.13c solo **mide** | Mover el borrado a un hilo es otro trabajo. Si la medida lo pide, será una tarea nueva |

## Fuera de este plan

- El auxiliar elevado y que la carpeta de Purifex se pueda escribir sin permisos (I1 de fondo).
- Mover el borrado a otro hilo (solo si F1.13c lo pide, y como tarea nueva).
- F1.7 (su causa) y F1.8: siguen en `FINISH_PLAN.md`. F1.14 ayuda con F1.7, pero no la cierra.
- Bluetooth (F2): puede ir en paralelo; no toca estos archivos salvo `fixes/bluetooth.rs`, que
  ya está en `system_tools`.

## Punto de partida (2026-12-05)

- Comprobación en verde en `fde14d0`, saltando la prueba de punta a punta
  (`app_cleanup::end_to_end`), que crea una tarea programada real.
- **F1.9 probado:** con `restore_delay_ms = 300`, `close_within(100 ms)` y una espera de
  900 ms después, hubo 2 devueltos y 0 anotados.
- **F1.13a probado:** sin `self.services.cancel_uninstall()` en `close_within`, las cinco
  pruebas `closing_*` pasan igual.
- **F1.11 probado** con la misma función `names_a_program`: no ve `Command::new(r"reg")`,
  `Command::new(REG)`, `Command::new(format!(…))`, `Command::new(String::from("reg"))`,
  `w!("regedit")`, `w!("nvml.dll")`, `HSTRING::from("cmd.exe")`, ni
  `let u = "https://x"; Command::new("reg")` (corta la línea en el `//` de la cadena).
- **F1.16 medido** (solo lectura): de 304 entradas de `HKLM`, 247 nombran el programa sin ruta, y
  todas son `MsiExec`. Ninguna sale rechazada hoy.
- Dónde está cada cosa:
  - Lo que se devuelve se anota en el hilo de la ventana (`Cleaning::record_restore` →
    `note_restored`, que escribe una línea `Restored` con `settles: Some(seq)`).
  - El hilo es `restore_run.rs`, sin forma de pararlo.
  - Lo caducado se suelta en `Core::read_quarantine` (`reading.rs`, una vez por ejecución, con
    `expired_checked`) → `Cleaning::expire_quarantine` (`cleaning/purging.rs`).
  - `poll_preparing` (`core/preparing.rs`) no hace nada si `model.preparing` es `None`, así que
    después de `close` la preparación nunca se recoge desde `Core`.
  - `system_places` (`finder.rs`) junta seis pasos que devuelven `Vec<Candidate>` y se traga los
    errores (y también los pánicos, con `join().unwrap_or_default()`).

## Conceptos nuevos

| Tipo / función | Dónde | Qué es |
|---|---|---|
| `went_back_alone(kind) -> bool` | `domain/cleanup_log.rs` | Si de un resto de ese tipo se puede saber, mirando el disco, que volvió a su sitio (D2) |
| `CleanupStore::settled_outside(&entry) -> bool` | `domain/ports.rs` | El adaptador dice si la copia ya no está en la cuarentena y hay algo en el sitio original |
| `Action::changes_the_computer(&self) -> bool` | `domain/view.rs` | D4 |
| `Found::not_read: Vec<String>` | `domain/ports.rs` | Lo que la búsqueda no pudo leer, con su motivo, en palabras para la persona |

## Bloque 1 · Lo grave

### F1.9 Lo devuelto queda anotado, también si se cierra a medias

1. `restore_run.rs`: `RestoreRun` guarda un `Arc<AtomicBool>` (`stop`). Antes de cada paso, el
   hilo lo mira y, si está puesto, no empieza ninguno más. Añade `pub fn stop(&self)`.
   Añade `stop_restore()` al contrato `Services` (`services/contract.rs`) y a su implementación,
   y en los dobles de prueba que lo implementen.
2. `core/closing.rs`, `close_within`: al terminar el bucle con `restoring` todavía puesto, llama
   a `self.services.stop_restore()` y después a `poll_restore()` una vez más, para anotar lo que
   ya haya llegado. El `log_warn!` pasa a decir cuántos pasos quedaron sin empezar y cuál estaba
   en marcha (su `seq`).
3. `domain/cleanup_log.rs`: añade `pub fn went_back_alone(kind: TraceKind) -> bool` (verdadero
   solo para `Folder` y `File`), con un test que nombra los demás tipos y su motivo.
4. `domain/ports.rs`, `CleanupStore`: añade `fn settled_outside(&self, entry: &CleanupEntry) -> bool`.
   En `LocalCleanup` (`quarantine.rs`) es: `!Path::new(&entry.kept).exists() &&
   Path::new(&entry.trace.location).exists()`. En el doble de prueba (`testing.rs`), es una
   lista de `seq` que se le da.
5. `cleaning/purging.rs`: `Cleaning::settle_put_back(&mut self) -> Result<Vec<CleanupEntry>, String>`.
   Recorre las entradas `Removed` que no tienen ya una línea que las salde, cuyo tipo cumple
   `went_back_alone` y cuya copia está fuera según `settled_outside`. Para cada una escribe la
   línea con `note_restored` y la devuelve. Va **antes** de `expire_quarantine`.
6. `core/reading.rs`, `read_quarantine`, en el mismo `if` que mira `expired_checked`: primero
   `settle_put_back`. Si devuelve algo, se dice: «Al cerrar Purifex quedaron cosas devolviéndose:
   N ya estaban en su sitio y ahora el historial lo dice.» Hay que añadirlo al mensaje de lo
   caducado, sin taparlo.
7. Tests:
   - En `core.rs`, la prueba de la revisión: `restore_delay_ms = 300`, `close_within(100 ms)`,
     esperar 900 ms, construir un `Core` nuevo sobre el mismo almacén (o llamar a
     `settle_put_back`) y comprobar que el número de devueltos es igual al de anotados.
   - Otra que, después de `stop_restore`, comprueba que el hilo no empieza ningún paso más.
   - Una de `settle_put_back` con una clave (`RegistryKey`) cuya copia «está fuera», que **no**
     se anota (D2).

**Hecho cuando:** pasan esas tres pruebas, y la línea de F1.6 en el registro de
`FINISH_PLAN.md` se corrige con una línea nueva que dice cómo es ahora.

### F1.10 `nvml.dll` solo desde `System32` o con su ruta completa

1. `sampler/nvml.rs`: cambia `LoadLibraryW` por `LoadLibraryExW`. Los sitios donde buscarla van
   como datos, con sus banderas:
   - `nvml.dll` con `LOAD_LIBRARY_SEARCH_SYSTEM32`;
   - `C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll` con
     `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32`, para que las DLL que
     necesite tampoco se busquen en el `PATH`.

   Las dos están en `Win32_System_LibraryLoader`, que ya se usa. Mira el `Cargo.toml` y, si
   falta algo, añádelo.
2. Esa ruta de `Program Files` está escrita a mano. Hay que sacarla de la carpeta real de
   programas, que se lee con `SHGetKnownFolderPath(FOLDERID_ProgramFiles)`. Si eso complica el
   cambio, deja la ruta a mano con un comentario y anótalo en el registro.
3. Un test en `nvml.rs`: todo sitio sin ruta completa lleva `LOAD_LIBRARY_SEARCH_SYSTEM32`, y
   ninguno se carga solo por su nombre.
4. (Con punto de decisión.) Llama a `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`
   desde una función de `platform` (`harden_dll_search()`), lo primero en `main` y en
   `purifexw`. Así, cualquier `LoadLibrary` que llegue más tarde tampoco mira la carpeta de
   Purifex ni el `PATH`. **Después**, haz una ejecución real: que abra la ventana, haga captura
   de Inicio y de Rendimiento, y que la GPU se lea (con NVIDIA). Si algo deja de funcionar,
   quita este paso, apunta en el registro qué se rompió y sigue sin él.

**Hecho cuando:** el test del paso 3 pasa, la ejecución real del paso 4 está anotada (con el
paso hecho o con el motivo por el que se quitó), y F1.11 incluye `nvml.rs` en su lista con
motivo.

### F1.11 La guarda de lanzar programas, por lista de archivos

1. En `architecture.rs`, cambia `names_a_program` y `no_program_is_started_by_its_name_alone`
   por `starts_or_loads_code(code: &str) -> bool`. Es verdadero si el código de producción (antes
   de `mod tests`) contiene `Command::new(`, `process::Command`, `ShellExecute`, `CreateProcess`,
   `LoadLibrary` o `WinExec`. Los comentarios no cuentan, pero corta la línea en `//` solo si el
   `//` no está dentro de una cadena: basta con contar las comillas que hay antes del `//`.
2. Constante `MAY_START_PROGRAMS: &[(&str, &str)]` con archivo y motivo, con los que hay hoy:

   | Archivo | Motivo |
   |---|---|
   | `system_tools.rs` | Las herramientas de Windows, por su ruta completa |
   | `app_cleanup/launcher.rs` | El desinstalador registrado; con permisos, solo con ruta completa |
   | `app_cleanup/as_the_person.rs` | El mismo desinstalador, sin permisos |
   | `install_monitor/runner.rs` | El instalador que eligió la persona, por su ruta |
   | `browser.rs` | Solo `https://` y carpetas que existen |
   | `regedit.rs` | `regedit` por la ruta de `system_tools` |
   | `elevation.rs` | Purifex mismo (`current_exe`), con `runas` |
   | `sampler/nvml.rs` | `nvml.dll` desde `System32` o con su ruta (F1.10) |

   Comprueba la lista con `grep` antes de escribirla: si un archivo de producción usa alguna de
   esas palabras y no está, o es un error que va al plan, o entra con su motivo.
3. La prueba falla si un archivo que no está en la lista usa alguna de esas palabras. También
   falla si un archivo de la lista ya no las usa, para que la lista no se llene de entradas
   viejas. `apps/fex-sonda/` y los archivos de pruebas siguen fuera, con el mismo comentario que
   ahora.
4. Pruebas de la propia función con cada forma que la revisión encontró: las ocho líneas de
   «Punto de partida» y `use std::process::Command as C;` tienen que dar verdadero, y
   `// Command::new("x")` falso.

**Hecho cuando:** pasan las pruebas del paso 4, y al poner a mano un `Command::new(r"reg")` en
un archivo que no está en la lista (por ejemplo `junk.rs`) la guarda falla. Pruébalo y quítalo.

### F1.12 Nada que cambie el equipo mientras se devuelve, ni devolver con algo a medias

1. `domain/view.rs`: `impl Action { pub fn changes_the_computer(&self) -> bool }` con un `match`
   que nombra **todas** las variantes, sin `_` (D4). Verdadero para: `Confirm`, `CleanChecked`,
   `RestoreApp`, `RestoreAll`, `RestoreBackup`, `UninstallUnelevated`, `RetryUninstall`,
   `ToggleStartup`, `MonitorStart`, `MonitorFinish`, `MonitorCancel`, `ImportLog` y
   `OpenRegistryKey` (que escribe la última clave de `regedit`). El resto, falso. Si alguna no
   está clara, déjala en verdadero y explícalo en un comentario.
2. `core/restoring.rs`, `waits_for_restore`: cambia la lista cerrada por
   `action.changes_the_computer()`.
3. `restore_asked`: si hay un borrado en marcha (`self.removing.is_some()`) o una desinstalación
   preparándose (`self.model.preparing.is_some()`), no empieza. Dice: «Espera: todavía se está
   quitando o preparando algo.»
4. Tests en `core.rs`:
   - con `removing_slowly(…)` en marcha, `RestoreApp` da el error y `log.restored` sigue vacío;
   - con una devolución lenta, `RetryUninstall` y `UninstallUnelevated` no lanzan nada
     (`log.launched` vacío);
   - en `domain`, un test que recorre las acciones «que no cambian nada» más usadas (`Go`,
     `SetQuery`, `SelectApp`) y las que sí.

**Hecho cuando:** pasan esas pruebas y las de devolver que ya había.

## Bloque 2 · Pruebas que digan la verdad

### F1.13 Las tres pruebas de la revisión

1. **(a)** `closing_while_an_uninstall_is_prepared_ends_at_once_and_starts_nothing`: desde `Core`
   no se puede ver si se llamó a `cancel_uninstall`. Haz esto:
   - quita «and_starts_nothing» del nombre, para que diga solo lo que demuestra;
   - añade una prueba en `uninstall_prep.rs`: con una preparación de 200 ms, `cancel()` y una
     espera de 400 ms, `poll()` da `Idle`, no `Done`.
2. **(b)** `closing_never_waits_past_its_limit_…`: comprueba que el tiempo es menor que el límite
   más una traza más 100 ms de margen (100 + 200 + 100 ms), en vez de 1 s. En el `//!` de
   `closing.rs`, di que el límite se mira entre una traza y la siguiente, y que una traza que ya
   ha empezado termina.
3. **(c)** La frase de F1.5 sobre los 50 ms se corrige en el registro de `FINISH_PLAN.md`: vale
   para devolver y para leer dispositivos, pero no para el borrado. Después se mide con
   `tools/respond.ps1` un borrado real de los restos de `fex-sonda`, la app de pruebas
   (`tools/sonda.ps1`, que trae claves, tareas y carpetas), siguiendo el recorrido de
   `TEST_APP_PLAN.md`. **Solo con la app de pruebas, nunca con una app del autor.** Se anota la
   pausa más larga y la media en `E2E_LOG.md`.

**Hecho cuando:**
- (a): poner un sleep en el doble y quitar el `cancel()` hace fallar la prueba nueva; pruébalo y
  vuelve a ponerlo.
- (b): la prueba pasa con el margen nuevo.
- (c): los números están anotados. Si alguna pausa pasa de 200 ms, hay una tarea nueva en
  `FINISH_PLAN.md` («el borrado, fuera del hilo de la ventana») y no se arregla aquí.

### F1.14 La búsqueda dice lo que no pudo leer

1. Los seis pasos de `system_places` (`finder.rs`) pasan a devolver
   `Result<Vec<Candidate>, String>`. Un paso que falla da su motivo con el nombre del sitio
   («tareas programadas: schtasks no respondió (código 1)»). Si un hilo hace pánico, también
   cuenta como no leído, en vez de desaparecer con `unwrap_or_default()`.
2. `Found` gana `not_read: Vec<String>`. Pásalo hasta el `CleanReport` igual que se pasa
   `incomplete`.
3. `ui/traces_dialog.rs`: si `not_read` no está vacío, añade «No se pudo mirar en: …. Pulsa
   «Buscar otra vez».» Va junto a la frase de `incomplete`, con la misma forma.
4. `end_to_end.rs`, `wait_until_listed`: si a los 10 s la tarea no aparece, hace `panic!` con un
   mensaje claro («el Programador de tareas no lista la tarea recién creada al cabo de 10 s»), en
   vez de seguir sin decir nada.
5. Tests:
   - de `parse_tasks`/`find_tasks` con una salida que falla (separa la llamada a `schtasks` de la
     lectura de su salida para poder darle una salida falsa);
   - de la UI, que muestra el aviso.

**Hecho cuando:** pasan esas pruebas, y en la línea de F1.7 del registro se dice si este cambio
explica aquel fallo. Explicarlo es que la próxima vez que falle, el mensaje diga por qué.

## Bloque 3 · Menores

### F1.15 La regla del perfil con rutas reales

1. Un puerto, o una entrada que se pasa a `worth_a_look`, con la carpeta de perfiles real
   (`ProfilesDirectory` de `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList`) y la
   carpeta pública (`Public`). La decisión sigue siendo pura y la ruta llega como parámetro.
2. `in_a_profile` quita el prefijo `\\?\` antes de comparar. Para `Public` y `Default`, la razón
   pasa a ser «está en una carpeta compartida de los perfiles», no «tu carpeta personal».
3. Tests: `\\?\C:\Users\ana\.bun`, `D:\Perfiles\ana\.bun` (con esa carpeta de perfiles) y
   `C:\Users\Public\Tool`, con la razón correcta en cada caso.

**Hecho cuando:** pasan esos tres casos y los de antes.

### F1.16 Sin ruta y con permisos: más herramientas conocidas y un mensaje que diga qué hacer

1. `WindowsTool` gana `Regsvr32`, `Wscript`, `Cscript` y `Wusa`, todos en `System32`. El test
   `every_tool_is_where_windows_keeps_it` ya comprueba que existen.
2. En `launcher.rs`, el mensaje de rechazo dice qué hacer: «Para esta, abre Purifex sin permisos
   de administrador, o quítala desde Configuración > Aplicaciones.»
3. Tests: `regsvr32 /u /s "C:\X\a.dll"` con permisos sale con la ruta de `System32`, y
   `winget uninstall x` sigue rechazado, con el mensaje nuevo.

**Hecho cuando:** pasan esas pruebas.

## Bloque 4 · Lo que encontró la revisión del bloque 1 (2026-12-05, Opus)

Revisión del diff `ce1f7ef..1704dfe`. La comprobación está en verde (sin la prueba de punta a
punta). F1.17 y F1.18 están **probadas** con pruebas de usar y tirar, ya quitadas. Van de más a
menos grave.

### F1.17 Las DLL que el `.exe` importa se cargan desde su carpeta (grave)

`SetDefaultDllDirectories` (F1.10) solo vale para lo que se carga **después** de `main`. Las
DLL que el `.exe` importa las carga Windows antes. En `target\release\purifex.exe` hay ocho
que no son `KnownDLLs`, y Windows las busca primero en la carpeta del `.exe`: `pdh`, `d2d1`,
`dwmapi`, `dwrite`, `sfc`, `cfgmgr32`, `powrprof` y `bcryptprimitives`.

**Probado:** una copia del `.exe` en una carpeta temporal, con una `dwmapi.dll` falsa (64 bytes)
al lado, termina con `0xC000012F` («no es una imagen válida»). Eso quiere decir que Windows cargó
la falsa. Una DLL de verdad dejada en `%LOCALAPPDATA%\Fexarium\apps\purifex\current` se
ejecutaría dentro del Purifex con permisos.

**Solución, también probada:** enlazar con `/DEPENDENTLOADFLAG:0x800`
(`LOAD_LIBRARY_SEARCH_SYSTEM32`). Con esa bandera, la misma copia con la misma DLL falsa
arranca normal (código `0x2`, igual que sin la DLL falsa).

1. `apps/purifex/build.rs` (nuevo, o el que haya): si `CARGO_CFG_TARGET_ENV` es `msvc`,
   `println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800")`, para que valga para
   `purifex` y `purifexw`. Fuera de `msvc`, nada: CI en Linux tiene que seguir en verde.
2. `apps/purifex/tests/dll_planting.rs`, siguiendo el modelo de `own_console.rs`. Para cada
   binario (`env!("CARGO_BIN_EXE_purifex")` y `purifexw`):
   - lo copia a una carpeta temporal propia;
   - lo ejecuta con un argumento que no hace nada y guarda su código de salida;
   - pone al lado una `dwmapi.dll` de 64 bytes, lo ejecuta otra vez y comprueba que sale con
     el **mismo** código, y que nunca es `0xC000012F`;
   - borra la carpeta.
   Antes del paso 1 esta prueba falla. Compruébalo.
3. Ejecución real con la carpeta de datos aparte, como en F1.10:
   - la ventana abre;
   - capturas de Inicio y de Rendimiento;
   - la GPU se lee;
   - con `Get-Process purifex | % Modules` se ve cargado el controlador de vídeo (en el
     equipo del autor, el de NVIDIA). Así se sabe que D2D usa la tarjeta y no el dibujo por
     software, que es en lo que acaba sin avisar si algo falla.

   Esto último también confirma `SetDefaultDllDirectories`, que nadie había mirado.
4. Corrige el registro de F1.10 en `FINISH_PLAN.md`: el commit `eb4e08d` dice «no library is
   looked for next to it», y eso solo era verdad para las DLL cargadas después de `main`.

**Hecho cuando:** la prueba del paso 2 falla sin la bandera y pasa con ella, y la ejecución del
paso 3 está anotada con el nombre del módulo de vídeo.

### F1.18 Se puede devolver con un desinstalador abierto, un lote o una instalación vigilada (media)

`restore_asked` espera si hay un borrado (`removing`) o una preparación (`preparing`), pero no
en estos casos:
- **Un desinstalador abierto** (`model.waiting` / `self.watching`). Probado: con el de
  «OBS Studio» abierto, `RestoreApp("Discord")` empieza («Devolviendo lo de Discord…»).
- **Un lote** (`model.batch`). Cuando acaba un desinstalador, `batch_step` → `start_next`
  prepara y abre el siguiente por su cuenta, sin pasar por ninguna `Action`, así que
  `changes_the_computer` no lo para aunque se esté devolviendo.
- **Una instalación vigilada** (`model.monitoring`). Lo que se devuelve entra en la diferencia
  de antes y después, y se apunta como instalado por otra app. Si después se desinstala esa
  app usando su registro, se quitaría lo que se acababa de devolver.

1. Una sola función en `core/restoring.rs`, `something_half_done(&self) -> Option<&'static str>`,
   que dice qué está a medias: borrado, preparación, desinstalador abierto, lote o instalación
   vigilada. `restore_asked` la usa y el mensaje nombra lo que hay a medias («Espera: hay un
   desinstalador abierto.»).
2. `start_next` (`core/batch.rs`) no empieza el siguiente mientras se devuelve. Lo deja para el
   primer `tick` en que `restoring` sea `None`; mientras tanto, el lote dice «esperando a que
   termine de devolver».
3. Tests en `core.rs`:
   - con un desinstalador abierto (como en
     `a_slow_restore_point_leaves_the_window_free_…`), `RestoreApp` no empieza;
   - lo mismo con `MonitorStart` hecho;
   - un lote de dos apps en el que se empieza a devolver mientras corre el primer
     desinstalador da «Espera»;
   - un lote cuyo primer desinstalador termina durante una devolución empezada antes del lote
     no abre el segundo hasta que la devolución acaba. Para eso hay que poder empezar a devolver
     y después el lote: si el paso 1 ya lo impide, este caso se cubre con la prueba de
     `start_next` del paso 2.

**Hecho cuando:** pasan esas pruebas y las de devolver que ya había.

### F1.19 Las guardas no leen dos archivos (media-baja)

`before_the_tests_module` corta en el primer `#[cfg(test)]` seguido de `mod tests`, y eso
incluye `mod tests;`, que va arriba del archivo. Así, todo lo que sigue no lo ve ninguna guarda
que use esa función: la de lanzar programas, la de líneas de producción ni la de `println!`.
Pasa en dos archivos:
- `crates/purifex-domain/src/disk/category.rs`: la declaración está en la línea 6 de 188;
- `crates/purifex-platform/src/disk/mod.rs`: en la línea 7 de 49.

1. Solo se corta en `mod tests {`. Un `#[cfg(test)] mod tests;` se salta (esa línea sola), y
   se sigue leyendo.
2. Un test de la función con los dos casos.

**Hecho cuando:** pasa ese test y las guardas siguen en verde con los dos archivos leídos
enteros. Si sale algo en rojo, se arregla en esta misma tarea o pasa a ser una tarea nueva.

### F1.20 La segunda regla de la guarda no protege nada (baja)

La regla de las cadenas anchas (`names_a_program_or_library`) se añadió para `w!("regedit")` y
similares, pero tal como está no sirve:
- **En los archivos de la lista** solo marca el archivo como «usado», así que no protege nada:
  un `w!("cmd.exe")` en `regedit.rs` pasaría.
- **Fuera de la lista**, una cadena por sí sola no lanza nada sin una de las palabras de la
  primera regla, y esa ya falla.
- Además se esquiva con `w!(r"regedit")`, `h!("cmd.exe")` y `HSTRING::from(r"cmd.exe")`.

1. La regla falla **en cualquier archivo**, también en los de la lista: ningún archivo puede
   escribir un nombre de programa o DLL sin ruta en una cadena ancha. Lo de los archivos
   permitidos tiene que llegar con su ruta (`system_tools`, `current_exe`, la ruta registrada).
2. Que vea también `w!(r"`, `h!("`, `h!(r"` y `HSTRING::from(r"`.
3. Añádelas al test `every_way_of_naming_a_program_that_slipped_by_is_seen`, junto con un caso
   en un archivo de la lista.

**Hecho cuando:** un `w!("cmd.exe")` puesto a mano en `regedit.rs` hace fallar la guarda.
Pruébalo y quítalo.

### F1.21 `settle_put_back` se fía de la ruta absoluta de la copia (baja)

`settled_outside` mira `entry.kept` tal como se escribió. Si la carpeta de datos cambia de
sitio, todas las copias «faltan»: por ejemplo, si se usó una carpeta aparte, se movió el perfil
o se restauró una copia de seguridad. Entonces cada resto cuyo sitio vuelve a existir, porque la
app se reinstaló, se anota como devuelto, y su copia de verdad se queda en la cuarentena sin
aparecer en la lista y sin soltarse nunca.

1. `settled_outside` devuelve `false` si `kept` no está dentro de la carpeta de cuarentena de
   **este** almacén (`base/quarantine/<seq>/…`).
2. Test en `quarantine.rs`: una entrada con `kept` fuera de la cuarentena y su sitio ocupado no
   cuenta como devuelta.
3. Corrige la fila de «Riesgos» de este plan que dice «no se pierde nada».

**Hecho cuando:** pasa ese test.

## Orden y dependencias

```
F1.9 ─► F1.12        (las dos tocan core/restoring.rs y closing.rs)
F1.10 ─► F1.11       (la lista de F1.11 incluye nvml.rs ya cambiado)
F1.13 después de F1.9 (b y a tocan las mismas pruebas de cierre)
F1.14, F1.15, F1.16  sueltas
```

El camino más corto a algo útil: F1.9 → F1.10 → F1.11 → F1.12, hechas. Tras la revisión del
bloque 1: **F1.17 → F1.18, y después F3.1**. Las dos cambian el paquete que el autor va a
probar, y hacer F3.1 antes obligaría a repetirlo. F1.13–F1.16 y F1.19–F1.21 pueden ir mientras
tanto o justo después, siempre antes de F4.

**Pausa de revisión (Opus)** al terminar el bloque 1, y otra al terminar todo.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| `SetDefaultDllDirectories` rompe algo que carga DLL de su propia carpeta (GPU, texto) | Punto de decisión en F1.10.4: ejecución real, y si falla se quita y se anota |
| `settle_put_back` marca como devuelto algo que la persona volvió a poner a mano | Es verdad que está en su sitio: el historial dice «ya estaba en su sitio», que es cierto. Una copia anotada fuera de la cuarentena de este almacén (la carpeta de datos cambió de sitio) nunca cuenta como devuelta (F1.21) |
| `changes_the_computer` bloquea un flujo que hoy funciona (un `Confirm` durante una devolución) | Es lo que se busca. Las pruebas de devolver que ya había deben pasar sin cambios; si una no pasa, se para y se pregunta |
| La guarda nueva sale en rojo por archivos que hoy son legítimos | El paso F1.11.2 hace primero el inventario con `grep`; cada uno entra con su motivo o se convierte en tarea |
| F1.13c mide sobre el equipo del autor | Solo con `fex-sonda` (la app de pruebas), nunca con apps reales; lo que se quita es suyo y vuelve con su propio recorrido |
