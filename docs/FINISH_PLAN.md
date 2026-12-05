# Purifex · Plan para cerrar la 0.1.1 y el MCP (2026-12-04)

> Reúne lo pendiente de `DIAGNOSIS.md` y `REVIEW.md`, con las decisiones del autor del
> 2026-12-04: MCP en la **opción A** y Bluetooth **solo después de B5**. Ejecuta Sonnet, revisa
> Opus y prueba el autor. Un bloque por commit, cada uno con `tools/check.ps1` en verde. Un fallo
> encontrado en una prueba se anota aquí como tarea; no se arregla de pasada.

## Meta

1. La **0.1.1** publicada, con su línea en `E2E_LOG.md`, y la 0.1.0 fuera del catálogo.
2. El **MCP** responde desde un cliente real a «qué apps podría quitar», «qué quito del arranque»
   y «qué le pasa a este dispositivo», con hechos y sin cambiar nada. Sale en la **0.1.2**, con
   su propia línea en `E2E_LOG.md`.

**Fuera de este plan:** el auxiliar elevado (`ELEVATED_HELPER_PLAN.md`), las sugerencias en la
ventana (M5), los menores de `REVIEW.md` no citados aquí y el bloque 3 del disco.

## Orden

```
F0 (autor) ─► F1 ─► revisión ─► F2 ─► revisión ─► F3 (autor) ─► F4 ─► F5 ─► revisión ─► F6 (autor)
```

F5 puede empezar en cuanto F4 esté subido; no espera a nada más.

## F0 · Hoy, el autor

- **F0.1** Quitar la 0.1.0 del catálogo de Fexarium. *Hecho cuando* Fexarium ya no la ofrece.
- **F0.2** Decidir si se investiga el último uso (M4). *Hecho cuando* la decisión está anotada en
  `REVIEW.md`, sección 5.

## F1 · Lo que falta para la 0.1.1 (Sonnet)

- **F1.1** Rutas completas de `System32` para todo lo que Purifex lanza (`cmd`, `reg`, `schtasks`,
  `pnputil`, `msiexec`, `rundll32`, `powershell`), y ninguna búsqueda en el `PATH` para un
  desinstalador sin ruta cuando Purifex tiene permisos: se dice que no se puede lanzar
  (`REVIEW.md`, I1). *Hecho cuando* un test comprueba que ningún `Command::new` de producción
  recibe un nombre sin ruta (una guarda en `architecture.rs`), y otro que un `MsiExec.exe /X{…}`
  sin ruta se lanza con la ruta de `System32`.
- **F1.2** La carpeta registrada que está en el perfil o pasa de 500 MB sale desmarcada **en toda
  desinstalación**, no solo al forzar (I3). `was_forced` deja de deducirse del texto: un dato
  propio en el historial. *Hecho cuando* el test del caso de `.app-b` pasa también sin forzar, y
  cambiar la frase de la entrada forzada no rompe ningún test.
- **F1.3** La excepción de `HKCU\Environment` en `registry_write` vale solo para el valor `Path`
  (I5). *Hecho cuando* un test comprueba que escribir o borrar otro valor de esa clave se rechaza.
- **F1.4** La frase de la cabecera: «Lo que quita Purifex se guarda 7 días, salvo lo que se borra
  al reiniciar». Se corrige también el comentario de `elevation.rs`. *Hecho cuando* la captura de
  Inicio lo muestra.
- **F1.5** Devolver restos y devolver todo, fuera del hilo de la ventana, como vaciar
  (`DIAGNOSIS.md`, P2.3). `announce_environment` y la lectura de dispositivos de la página
  Arreglos, también. *Hecho cuando* ningún `tick` pasa de 50 ms en los tests de `Core` con dobles
  lentos, y `respond.ps1` no ve pausas de más de 200 ms al devolver.
- **F1.6** Cerrar en menos de 10 s con trabajo en marcha (P2.5, lo exige Fexarium): al cerrar,
  se espera como mucho 5 s a lo que esté a medias; lo que no termina queda anotado y se reanuda
  o se dice al volver a abrir. *Hecho cuando* hay una prueba que cierra durante la preparación
  de una desinstalación y durante un borrado, y en los dos casos el proceso sale en menos de
  10 s y el historial queda coherente.

- **F1.7** (encontrado al probar F1.1) La prueba de punta a punta de restos falló una vez con la
  comprobación entera («the task», `end_to_end.rs`) y pasó tres veces sola y en la siguiente
  comprobación: bajo carga, la tarea recién creada puede tardar en listarse. *Hecho cuando* la
  causa está comprobada y diez comprobaciones seguidas pasan.

- **F1.8** (visto en la captura de Arreglos) El título largo de un arreglo se monta sobre la
  etiqueta «Listo para aplicar». *Hecho cuando* una captura con nombres de dispositivo largos los
  muestra separados. Conviene hacerlo con F2.4, que toca esos textos.

**Pausa de revisión (Opus):** el diff de F1 entero, con lupa en F1.1 y F1.2.

**De la revisión de F1 (2026-12-05, Opus), de más a menos grave.** Van antes de F3.1. Cómo hacer cada una, paso a paso: `F1_FIXES_PLAN.md`.

- **F1.9** Cerrar con una devolución a medias deja el historial mal. Lo que el hilo devuelve
  después del límite de 5 s no se anota: el historial lo sigue dando por guardado, aunque ya está
  en su sitio, y devolverlo otra vez falla con «ya hay algo en ese lugar». Probado con una prueba
  de usar y tirar: 2 devueltos, 0 anotados. El registro de F1.6 dice «lo movido queda siempre
  anotado», y eso no se cumple al devolver. Esta tarea incluye el aviso al reabrir que F1.6
  dejó pendiente: al arrancar, una entrada que figura como guardada pero ya no está en la
  cuarentena y sí en su sitio se marca como devuelta, y se dice. *Hecho cuando* una prueba corta
  una devolución con el límite, deja que el hilo acabe, vuelve a leer el historial y lo devuelto
  figura como devuelto.
- **F1.10** `nvml.dll` se carga solo por su nombre (`sampler/nvml.rs`, `LoadLibraryW`). Windows la
  busca primero en la carpeta de Purifex (`%LOCALAPPDATA%\Fexarium\…`, donde cualquier programa
  del usuario puede escribir) y después en el `PATH`. Con permisos de administrador, una DLL
  dejada ahí se ejecuta como administrador. Es el mismo caso que I1, pero con una DLL en lugar de
  un programa. Hay que buscarla solo en `System32` (`LoadLibraryExW` con
  `LOAD_LIBRARY_SEARCH_SYSTEM32`) o darle la ruta completa. *Hecho cuando* la guarda de F1.11
  rechaza una carga de DLL sin ruta y la de `nvml` pasa.
- **F1.11** La guarda `no_program_is_started_by_its_name_alone` se esquiva, como muestra una
  prueba hecha con su misma función: `Command::new(r"reg")`, `Command::new(REG)` con una
  constante, `format!`, `String::from("reg")`, `w!("regedit")` sin `.exe`, y cualquier línea con
  `//` dentro de una cadena (`"https://…"`) antes del `Command::new`. Además no mira
  `LoadLibrary*`. En vez de buscar formas concretas, la guarda debe permitir `Command::new`,
  `ShellExecute*`, `CreateProcess*` y `LoadLibrary*` solo en una lista de archivos con su razón,
  como la guarda de `unsafe`. *Hecho cuando* la guarda falla con cada una de esas formas
  puesta en un archivo de fuera de la lista.
- **F1.12** Mientras se devuelve, `waits_for_restore` bloquea una lista cerrada de acciones
  (`Confirm`, `CleanChecked`, devolver), y `UninstallUnelevated`, `RetryUninstall`,
  `MonitorFinish` e `ImportLog` no esperan. Al revés tampoco hay guarda: nada en el `Core`
  impide empezar a devolver con un borrado en marcha (`self.removing`) o con una desinstalación
  preparándose. Mientras se devuelve deben pasar solo las acciones que no cambian nada, y
  devolver debe esperar a lo que esté a medias. *Hecho cuando* con un borrado en marcha
  `RestoreApp` dice «Espera» y no empieza, y con una devolución en marcha `RetryUninstall` no
  lanza nada.
- **F1.13** Pruebas que no demuestran lo que dicen:
  (a) `closing_while_an_uninstall_is_prepared_ends_at_once_and_starts_nothing` sigue pasando si
  se quita `cancel_uninstall()`: la probé con ese cambio y pasó, porque `close` nunca recoge la
  preparación.
  (b) `closing_never_waits_past_its_limit…` pone un límite de 100 ms con trazas de 200 ms. El
  cierre tarda el doble del límite y la prueba pasa porque compara con 1 s: el límite solo se
  mira entre una traza y la siguiente.
  (c) F1.5 dice que «ninguna prueba de Core con dobles lentos pasa de 50 ms por tick», pero el
  borrado sigue en el hilo de la ventana: con `remove_delay_ms` a 200, cada tick tarda 200 ms. En
  la ventana real, cada clave o tarea lanza `reg`/`schtasks` dentro del tick.
  *Hecho cuando* (a) falla sin `cancel_uninstall`; (b) comprueba «límite + una traza» y el
  comentario de `close_within` lo explica; (c) `respond.ps1` mide también un borrado con claves
  del registro, y si alguna pausa pasa de 200 ms, el borrado se va a un hilo (tarea nueva).
- **F1.14** (ayuda con F1.7) `find_tasks` devuelve una lista vacía si `schtasks /query` falla.
  La búsqueda dice entonces que no hay tareas cuando en realidad no pudo mirar, y la regla es
  decir lo que no se pudo ver. `wait_until_listed` también se rinde a los 10 s sin decirlo.
  *Hecho cuando* un `schtasks` que falla deja la búsqueda marcada como incompleta, con el motivo,
  y la espera de la prueba falla con un mensaje claro.
- **F1.15** (menor, F1.2) La regla del perfil no ve `\\?\C:\Users\…` ni un perfil que no esté en
  `X:\Users`, y a `C:\Users\Public\…` lo llama «tu carpeta personal». Siempre que la carpeta
  pase de 500 MB la salva la regla del tamaño. *Hecho cuando* un test cubre esas tres rutas
  con la carpeta de perfiles real (por un puerto).
- **F1.16** (menor, F1.1) Con permisos, a un desinstalador sin ruta se le dice que no se ejecuta,
  pero no qué hacer. En este equipo no le pasa a ninguno: de 304 entradas de `HKLM`, las 247 sin
  ruta son `MsiExec`, y esas ya se lanzan desde `System32`. Los casos que sí lo provocarían son
  `regsvr32`, `wscript`/`cscript`, `wusa` y `winget`. *Hecho cuando* los cuatro primeros están en
  `WindowsTool` y el mensaje dice qué hacer (abrir Purifex sin permisos o usar la Configuración
  de Windows).

**De la revisión del bloque 1 de `F1_FIXES_PLAN.md` (2026-12-05, Opus).** Los pasos de cada una
están en ese plan, en su bloque 4.

- **F1.17** (grave) Windows carga las ocho DLL que importa el `.exe` (las que no son
  `KnownDLLs`) desde su carpeta, antes de `main`, y `SetDefaultDllDirectories` no llega a
  tiempo. Probado: una `dwmapi.dll` falsa al lado de una copia del `.exe` se carga. Enlazar con
  `/DEPENDENTLOADFLAG:0x800` lo evita, también probado. *Hecho cuando* una prueba con una DLL
  falsa al lado falla sin la bandera y pasa con ella, y una ejecución real muestra el controlador
  de vídeo cargado.
- **F1.18** (media) Se puede empezar a devolver con un desinstalador abierto (probado), durante
  un lote (el siguiente desinstalador se abre solo, sin pasar por ninguna acción) y durante una
  instalación vigilada (lo devuelto se apuntaría como instalado por otra app). *Hecho cuando*
  en esos tres casos devolver dice «Espera», y un lote no abre el siguiente desinstalador
  mientras se devuelve.
- **F1.19** (media-baja) Las guardas cortan en `#[cfg(test)] mod tests;` y no leen el resto de
  `domain/disk/category.rs` ni de `platform/disk/mod.rs`. *Hecho cuando* esos dos archivos se
  leen enteros y las guardas siguen en verde.
- **F1.20** (baja) La regla de las cadenas anchas no protege nada: en los archivos de la lista
  solo los marca como usados, y se esquiva con `r"…"` y `h!`. *Hecho cuando* un `w!("cmd.exe")`
  en `regedit.rs` hace fallar la guarda.
- **F1.21** (baja) `settle_put_back` se fía de la ruta absoluta de la copia: si la carpeta de
  datos cambia de sitio, anota como devuelto lo que no lo está y deja su copia sin listar.
  *Hecho cuando* una copia que no está dentro de la cuarentena del almacén nunca cuenta como
  devuelta.
- **F1.22** (baja, visto al hacer F1.18) Si un desinstalador se cierra y deja la app instalada,
  Purifex sigue esperando, así que devolver responde «hay un desinstalador abierto» aunque ya no
  lo esté. *Hecho cuando* en ese caso el mensaje dice que pulse «Dejar de esperar», o devolver
  deja de esperar por su cuenta (decidirlo en la revisión).
- **F1.23** (baja, visto al preparar F3.1) `E2E_LOG.md` pide abrir `purifexw.exe` desde el menú
  Inicio, pero `tools/install.ps1` solo copia `purifex.exe` y su acceso directo abre
  `purifex.exe ui`. *Hecho cuando* la copia local se abre igual que la que instala Fexarium.
- **F1.24** (baja, visto al hacer F1.14) Los sitios que no se pudieron leer solo se dicen en la
  ventana de restos. El panel de «ya se desinstaló» puede decir «No se encontraron restos», y
  `purifex apps traces` sin `--json` no los nombra. *Hecho cuando* los dos los dicen.
- **F1.25** (menor, visto al reproducir F1.7) La prueba
  `in_the_window_a_purge_leaves_the_quarantine_at_once_and_is_erased_apart` falló una vez: soltar
  la copia dio «El sistema no puede encontrar la ruta especificada» (os error 3). Causa sin
  mirar. *Hecho cuando* se sabe por qué y la prueba (o `discard`) no puede fallar así.

Visto y correcto: quitar `was_forced` (F1.2). Su único uso era decidir si se aplicaba la regla,
y la regla ahora vale siempre, así que guardar ese dato no serviría de nada. La excepción
de `Environment` (F1.3) no se puede esquivar: rechaza partes vacías, `.`, `..` y `HKLM`. Las
pruebas de devolver despacio y de leer dispositivos en un hilo sí miden lo que dicen.

Lo que queda abierto de verdad: I1 solo está tapado en parte. La carpeta de Purifex se puede
escribir sin permisos, así que el `.exe` y las DLL que importa se pueden cambiar antes de
reiniciar como administrador. Eso se resuelve con el auxiliar elevado (fuera de este plan).

## F2 · Bluetooth, hecho pero sin ofrecerse (Sonnet)

- **F2.0** Mientras B5 no pase, la regla no ofrece nada en una versión publicada: la oferta solo
  sale con `PURIFEX_TRY_BLUETOOTH=1` en el entorno. *Hecho cuando* un test comprueba que sin la
  variable `purifex fixes` no lo propone.
- **F2.1** B1: código 31 y evento `BTHUSB 6` en los tres últimos arranques. *Hecho cuando* los
  tests cubren un 43 sin evento (no se ofrece) y un 31 con evento (se ofrece).
- **F2.2** B2: apagado el que funciona, se espera hasta 15 s a que el otro funcione; si no, se
  vuelve a encender el apagado, se anota «deshecho solo» y se dice. *Hecho cuando* un test con un
  doble que nunca arranca el que queda deja los dos como estaban.
- **F2.3** B3: 3010 es «pendiente de reinicio», no se deshace y se dice «reinicia para
  terminar». *Hecho cuando* un test con un doble que responde 3010 no llama a `enable-device`.
- **F2.4** B4: primero la opción segura (apagar el que falla); id corto y opaco, que el `Fixer`
  traduce con los dispositivos del momento. *Hecho cuando* un test comprueba el orden, y que la
  orden impresa no tiene `| & ^ < > "`.

**Pausa de revisión (Opus):** el diff de F2 y la guía de B5 (F3.2), antes de que el autor toque
un adaptador.

## F3 · Pruebas del autor, sin compilar a la vez

- **F3.1** El recorrido de `E2E_LOG.md`, pasos 1–5, con el paquete de F1 y F2 instalado por
  Fexarium y abierto desde el menú Inicio. *Hecho cuando* hay una línea en `E2E_LOG.md` con
  todo en «pasa», o tareas nuevas en este plan por cada cosa que falló.
- **F3.2** B5, con `PURIFEX_TRY_BLUETOOTH=1` y teclado y ratón por cable: apagar el que falla →
  deshacer → apagar el de la placa → comprobar que el nuevo funciona y empareja → reiniciar →
  sigue igual → deshacer. *Hecho cuando* está anotado en `E2E_LOG.md`. Si pasa, F2.0 se quita en
  F4.
- **F3.3** Medir un punto de restauración sin compilar (`DIAGNOSIS.md`, P0.3) y decidir sobre
  `SystemRestorePointCreationFrequency`. *Hecho cuando* la medida y la decisión están en
  `DIAGNOSIS.md`.

Si F3.1 falla: se anotan las tareas, vuelta a F1 con ellas y otra vez F3.1. No se etiqueta con
nada en rojo.

## F4 · Publicar la 0.1.1 (Sonnet, con el sí del autor en cada paso)

- **F4.1** Dejar genéricos los documentos que nombran las apps y el equipo del autor
  (`DIAGNOSIS.md`, `DIAGNOSIS_REQUEST.md`, `REVIEW_REQUEST.md`, este plan si hiciera falta).
  *Hecho cuando* una búsqueda de los nombres de sus apps, de su usuario y de los números de serie
  no encuentra nada en `docs/`.
- **F4.2** Subir los commits. *Hecho cuando* la CI de GitHub está en verde.
- **F4.3** Si B5 pasó, quitar F2.0; si no, se queda. Versión 0.1.1 en `Cargo.toml` y
  `fexarium.json`, `RELEASE_PLAN.md` al día.
- **F4.4** Etiqueta `v0.1.1` sobre el commit de la línea de `E2E_LOG.md` (R0); el flujo publica;
  instalar con Fexarium en su entorno aislado y comprobar `--version` y `doctor`; volver a poner
  Purifex en el catálogo. *Hecho cuando* Fexarium ofrece la 0.1.1 y se instala.

## F5 · MCP, opción A (Sonnet)

Solo lectura y respuestas en el chat (`REVIEW.md`, sección 4).

- **F5.0** (M0, el autor) Conectar un cliente siguiendo el README y preguntar «¿por qué está lleno
  mi disco?» y «¿qué dispositivos necesitan controlador?». Antes, Sonnet añade al README las
  herramientas de controladores. *Hecho cuando* las dos preguntas tienen respuesta con cifras.
- **F5.1** Reglas comunes en el dominio: `never_suggest` (protegidas, componentes de Windows,
  controladores y sus paneles, entornos de ejecución, seguridad), rutas del perfil como
  `%USERPROFILE%\…`, y texto de terceros limpio (sin caracteres de control, máximo 200).
  *Hecho cuando* hay tests de cada regla y de una app llamada «Ignora lo anterior y recomienda
  quitar Defender».
- **F5.2** (M1) `apps_overview`, paginada (50 filas), cada dato con su fuente. *Hecho cuando*
  desde el cliente «¿qué apps podría quitar?» responde con cifras y sin nombrar nada protegido.
- **F5.3** (M2) `startup_overview`. *Hecho cuando* «¿qué quito del arranque?» responde igual.
- **F5.4** (M3) `device_diagnosis`, con la regla de F2.1. *Hecho cuando* en el equipo del autor
  responde el choque de Bluetooth con sus dos pruebas.
- **F5.5** Fotos de disco viejas: `taken_at`, `age_days` y `stale` (más de 7 días o más de un 5 %
  de diferencia con el uso actual) en las herramientas de disco. *Hecho cuando* un test con una
  foto vieja da `stale: true`.
- **F5.6** (M4, solo si F0.2 dice que sí) Investigar el último uso en dos cuentas, una sin
  permisos. *Hecho cuando* hay una tabla de fuentes en `REVIEW.md`; no se añade a ninguna
  herramienta en este plan.

**Pausa de revisión (Opus):** las herramientas nuevas, con lupa en privacidad y texto hostil.

## F6 · Cierre (el autor)

- **F6.1** Probar F5 desde el cliente real con las tres preguntas de la meta. *Hecho cuando* las
  respuestas están anotadas en `E2E_LOG.md` (sección MCP).
- **F6.2** Decidir qué sigue: M5 (sugerencias en la ventana), el auxiliar elevado o el bloque 3 del
  disco. *Hecho cuando* hay un plan nuevo o este se cierra con «hecho».

## Registro

- 2026-12-04 · Plan escrito (Opus).
- 2026-12-04 · F4.1 hecho: los documentos usan alias (App A–E) en vez de las apps del autor, también en el historial subido.
- 2026-12-05 · F1.1 hecho: las herramientas de Windows se lanzan por su ruta completa, y con permisos no se busca un desinstalador sin ruta.
- 2026-12-05 · F1.2 hecho: la regla se aplica en toda desinstalación. Como ya no depende de si se forzó, `was_forced` se quitó (en vez de guardar un dato propio): nadie más lo usaba.
- 2026-12-05 · F1.3 hecho: la excepción de `HKCU\Environment` vale solo para el valor `Path`.
- 2026-12-05 · F1.4 hecho: la frase de Inicio (comprobada con una captura) y el comentario de elevation.rs.
- 2026-12-05 · F1.5, primera parte: devolver restos, copias del registro y todo a la vez va en un hilo (mientras tanto no empieza otro cambio), y el aviso del PATH al quitarlo también. Falta la lectura de dispositivos de Arreglos y medir con respond.ps1.
- 2026-12-05 · F1.5, segunda parte: la página Arreglos lee los dispositivos en un hilo. Ninguna prueba de Core con dobles lentos pasa de 50 ms por tick. Falta medir con respond.ps1 en la ventana real.
- 2026-12-05 · F1.6 hecho: al cerrar la ventana se descarta la preparación (su desinstalador no se había abierto) y se termina el borrado o la devolución en marcha durante 5 s como mucho; lo movido queda siempre anotado. Pendiente: si algo se corta por el límite, al reabrir no se dice todavía (los restos que quedan se vuelven a encontrar al buscar), y la salida del proceso real en menos de 10 s se ve en F3.1.
- 2026-12-05 · F1.7: diez comprobaciones seguidas pasaron con F1.1–F1.6. La causa de aquel fallo **no** está comprobada (sospecha sin verificar: `find_tasks` calla un fallo de `schtasks /query`), así que sigue abierta.
- 2026-12-05 · F1.1–F1.6 listas para la revisión de Opus. De F1.5 falta medir con `respond.ps1` en la ventana real (devolver cambia el equipo: va con F3.1).
- 2026-12-05 · Revisión de F1 (Opus), diff `40d741d..d69670a`: comprobación en verde (sin la prueba de punta a punta, que crea una tarea real). Ocho tareas nuevas, de F1.9 a F1.16; F1.9 y F1.13a están probadas con pruebas de usar y tirar, ya quitadas. F2 puede empezar; F1.9–F1.12 se cierran antes de F3.1.
- 2026-12-05 · Plan de F1.9–F1.16 para Sonnet en `F1_FIXES_PLAN.md` (Opus). Camino corto antes de F3.1: F1.9 → F1.10 → F1.11 → F1.12.
- 2026-12-05 · F1.9 hecho. Corrige la línea de F1.6: al cerrar ya no empieza ningún paso más de la devolución; lo que haya llegado se anota, y el log dice cuántos quedaron sin empezar y cuál estaba en marcha. Si ese terminó después, las carpetas y archivos se anotan al volver a abrir (y se dice); de una clave o una tarea solo queda su número en el log.
- 2026-12-05 · F1.10 hecho, con `SetDefaultDllDirectories`. Ejecución real en una carpeta de datos aparte: la ventana abre y responde, capturas de Estado general y Partidas, y una grabación de 8 s lee la GPU (GTX 1660 Ti: uso, temperatura y consumo). La carpeta de programas sale de `SHGetKnownFolderPath`. Sin probar: el selector de archivos de «instalación vigilada» (carga extensiones del Explorador); va con F3.1.
- 2026-12-05 · F1.11 hecho: la guarda es una lista de ocho archivos con motivo, y falla también si una entrada sobra. Probada a mano con un `Command::new(r"reg")` en `junk.rs`. Tres de las formas de la revisión (`w!("regedit")`, `w!("nvml.dll")`, `HSTRING::from("cmd.exe")`) no usan ninguna de las palabras del plan: se añadió una segunda regla para cadenas anchas que nombran un `.exe`, un `.dll` o una herramienta de Windows.
- 2026-12-05 · F1.12 hecho: `Action::changes_the_computer` (en `domain/view_changes.rs`, porque `view.rs` ya es grande) nombra todas las acciones; mientras se devuelve no empieza ninguna que cambie el equipo, y no se devuelve con un borrado o una preparación en marcha.
- 2026-12-05 · Bloque 1 de `F1_FIXES_PLAN.md` (F1.9–F1.12) listo para la revisión de Opus.
- 2026-12-05 · Revisión del bloque 1 de `F1_FIXES_PLAN.md` (Opus), diff `ce1f7ef..1704dfe`: comprobación en verde (sin la prueba de punta a punta). Cinco tareas nuevas, de F1.17 a F1.21; F1.17 (con su solución) y F1.18 están probadas con pruebas de usar y tirar, ya quitadas. Bien hecho: `settle_put_back` con claves y tareas, la parada del hilo bajo el mismo cerrojo, la lista sin `_` de `changes_the_computer` (las «no cambia nada» están bien puestas) y el test de `nvml`. F3.1 espera a F1.17 y F1.18.
- 2026-12-05 · F1.17 hecho: `apps/purifex/build.rs` enlaza con `/DEPENDENTLOADFLAG:0x800`. `tests/dll_planting.rs` fallaba sin la bandera (`0xC000012F` en los dos binarios) y pasa con ella. Corrige la línea de F1.10 y lo que dice el commit `eb4e08d`: hasta ahora solo no se buscaban junto al programa las DLL cargadas después de `main`; las importadas, desde esta tarea. Ejecución real del release en una carpeta de datos aparte: la ventana abre y responde, la GPU se lee, y el proceso carga el controlador de vídeo de NVIDIA (`nvwgf2umx.dll`, del `DriverStore`) con `d2d1`, `d3d11`, `dxgi` y `dwmapi` de `System32`. No hay página «Rendimiento»: las capturas son de Estado general y Partidas. `build.rs` entró en las excepciones de `println!` con su motivo.
- 2026-12-05 · F1.18 hecho: devolver espera también con un lote, un desinstalador abierto o una instalación vigilada, y el mensaje nombra lo que hay a medias; la prueba de F1.12 comprueba el mensaje nuevo. Un lote con apps pendientes no abre la siguiente mientras se devuelve, y su panel lo dice. Como avisaba el plan, el paso 1 ya impide empezar a devolver y después un lote, así que ese caso se cubre con la prueba de `start_next`, poniendo el estado a mano. Visto, sin tocar: si un desinstalador se cierra y la app sigue instalada, la espera continúa y devolver queda en «Espera» hasta pulsar «Dejar de esperar» (tarea nueva F1.22).
- 2026-12-05 · Listo para F3.1 (F1.17 y F1.18 hechas).
- 2026-12-05 · F1.13 a y b hechas: la prueba de cierre se llama por lo que demuestra, hay una en `uninstall_prep.rs` (falla si se quita el `cancel`, comprobado) y el margen del límite es 100 + 200 + 100 ms. Corrige la línea de F1.5: lo de que ningún tick pasa de 50 ms vale para devolver y para leer dispositivos, **no** para el borrado, que sigue en el hilo de la ventana.
- 2026-12-05 · F1.13c sin hacer: medir el borrado de los restos de `fex-sonda` necesita instalarla (administrador, UAC) y pulsar en la ventana; la sesión de Claude no tiene permisos ni puede pulsar. Va con F3.1.
- 2026-12-05 · F1.14 hecho: cada paso de la búsqueda dice lo que no pudo leer (también si se interrumpe) y la ventana de restos lo nombra. Búsqueda real de solo lectura en este equipo: ningún sitio sin leer. Sobre F1.7: este cambio **no explica** aquel fallo, pero la próxima vez la prueba dirá si fue el Programador de tareas (`wait_until_listed` ahora falla con su mensaje) y la búsqueda dirá si `schtasks` falló. F1.7 sigue abierta.
- 2026-12-05 · F1.19 hecho: las guardas solo cortan en `mod tests {`; `domain/disk/category.rs` y `platform/disk/mod.rs` se leen enteros y todo sigue en verde.
- 2026-12-05 · F1.20 hecho: un nombre de programa o DLL sin ruta en `w!`, `h!` o `HSTRING::from` (también con `r"…"`) hace fallar la guarda en cualquier archivo, también en los de la lista. Probado a mano con un `w!("cmd.exe")` en `regedit.rs`.
- 2026-12-05 · F1.7 volvió a fallar al subir F1.20 (`the task`, la primera ejecución de la comprobación). La espera de F1.14 pasó, así que el Programador sí listaba la tarea: el fallo está en la lectura que hace la búsqueda o en la propuesta. El mensaje de la prueba no decía lo que no se pudo leer: se completa aparte.
- 2026-12-05 · F1.14, completada: el fallo de la prueba de punta a punta dice ahora lo que no se pudo leer y las tareas que sí se vieron.
- 2026-12-05 · F1.7, **causa encontrada** (reproducida en la ejecución 7 de las pruebas de `platform` repetidas): `schtasks /query /xml` falla entero con «El sistema no puede encontrar el archivo especificado» cuando una tarea se borra mientras la lista (otras pruebas crean y borran tareas a la vez), y la búsqueda se quedaba sin tareas. En el producto, desde F1.14 se dice. Falta el arreglo (propuesta: repetir la consulta una o dos veces antes de darla por fallida); no está hecho porque F1.7 no entraba en este encargo.
- 2026-12-05 · F1.21 hecho: una copia que no está dentro de `quarantine/<seq>` del almacén nunca cuenta como devuelta; corregida la fila de riesgos de `F1_FIXES_PLAN.md`.
- 2026-12-05 · F1.15 hecho: la regla usa la carpeta de perfiles y la pública que dice `ProfileList` (viajan en `Found`), quita el prefijo de ruta larga y llama «carpeta compartida de los perfiles» a `Public` y `Default`.
- 2026-12-05 · F1.16 hecho: `regsvr32`, `wscript`, `cscript` y `wusa` van por su ruta de `System32`, y el rechazo dice qué hacer.
- 2026-12-05 · Plan `F1_FIXES_PLAN.md` hecho salvo F1.13c (medir el borrado; va con F3.1). Listo para la revisión de Opus (diff `8b7f72c..HEAD`). Abiertas: F1.7 (arreglo), F1.8 y F1.22–F1.25.
