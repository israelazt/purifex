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

## Orden y dependencias

```
F1.9 ─► F1.12        (las dos tocan core/restoring.rs y closing.rs)
F1.10 ─► F1.11       (la lista de F1.11 incluye nvml.rs ya cambiado)
F1.13 después de F1.9 (b y a tocan las mismas pruebas de cierre)
F1.14, F1.15, F1.16  sueltas
```

El camino más corto a algo útil: F1.9 → F1.10 → F1.11 → F1.12. Con esas cuatro, F3.1 puede
hacerse. Las demás pueden ir mientras tanto o justo después, siempre antes de F4.

**Pausa de revisión (Opus)** al terminar el bloque 1, y otra al terminar todo.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| `SetDefaultDllDirectories` rompe algo que carga DLL de su propia carpeta (GPU, texto) | Punto de decisión en F1.10.4: ejecución real, y si falla se quita y se anota |
| `settle_put_back` marca como devuelto algo que la persona volvió a poner a mano | Es verdad que está en su sitio: el historial dice «ya estaba en su sitio», que es cierto. La copia ya no existe, así que no se pierde nada |
| `changes_the_computer` bloquea un flujo que hoy funciona (un `Confirm` durante una devolución) | Es lo que se busca. Las pruebas de devolver que ya había deben pasar sin cambios; si una no pasa, se para y se pregunta |
| La guarda nueva sale en rojo por archivos que hoy son legítimos | El paso F1.11.2 hace primero el inventario con `grep`; cada uno entra con su motivo o se convierte en tarea |
| F1.13c mide sobre el equipo del autor | Solo con `fex-sonda` (la app de pruebas), nunca con apps reales; lo que se quita es suyo y vuelve con su propio recorrido |
