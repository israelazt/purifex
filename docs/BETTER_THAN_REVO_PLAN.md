# Purifex · Desinstalar mejor que Revo (plan, 2026-11-24)

> Estado: **en marcha** (M.0b, M.1–M.14 y U.1 hechas; faltan las pruebas del autor, M.0 y M.15). Lo ejecuta Sonnet, tarea a tarea; Opus prueba y
> revisa. **Todas las decisiones están tomadas** (2026-11-28, ver «Decisiones»). Lo que toca ahora
> está en «Para el 2026-11-29», al final, y **manda sobre «Orden y dependencias»**. Este plan **manda sobre el orden** de `UNINSTALL_UX_PLAN.md`: las tareas de
> aquel que se usan (A.5b, A.7, D.1–D.5, B.1, E.1) se ejecutan cuando este plan lo dice, con los
> pasos escritos allí.

## Cómo usar este plan (para quien lo ejecuta)

- Una tarea = un commit, con `tools/ship.ps1` y `tools/check.ps1` en verde. Mira el CI con `gh`.
- Código, tests y commits en inglés; este documento en español.
- **Cada tarea se nota al usarla.** Si una tarea no cambia nada visible ni medible en la ventana
  real, para y pregunta.
- Tras cada tarea que toca la ventana: `tools/respond.ps1` (M.1) durante el recorrido, y la cifra
  va al commit.
- Cuando una tarea dice «haz X de `UNINSTALL_UX_PLAN.md`», sigue esos pasos al pie de la letra.

## Objetivo

Que desinstalar con Purifex sea **más corto, más claro y más completo** que con Revo:

| | Revo Pro (de memoria; se mide en M.0) | Purifex al acabar este plan |
|---|---|---|
| Preguntas de la app (sin contar las del desinstalador de la app) | 3: desinstalar, borrar registro, borrar archivos. Además hay que elegir modo | **1**, más el permiso de Windows una sola vez |
| Clics fuera del desinstalador | ~12 | **≤ 4**: Desinstalar, Desinstalar y limpiar, Quitar N restos, Cerrar |
| Ventana congelada | No | **Nunca más de 100 ms** sin responder, medido |
| Cada espera tiene indicador | Sí | Sí, y dice qué está haciendo |
| Restos | Lista en dos pantallas | Una lista; se puede **devolver todo** con un clic |
| Lo que queda tras limpiar | — | **Revo no encuentra nada** (Fex Sonda, `TEST_APP_PLAN.md` P.2) |

### El recorrido

1. **«Desinstalar X»**: una sola pregunta, que explica en cuatro líneas lo que va a pasar, con el
   botón **«Desinstalar y limpiar»**. Sin administrador, el botón lleva el escudo y la línea
   «Windows te pedirá permiso una vez». Purifex se reabre como administrador y sigue solo, **sin
   volver a preguntar**.
2. **«Preparando»**: copia del registro y punto de restauración, cada una con su indicador y una ✓
   al terminar. La ventana responde.
3. **«Desinstalando X»**: el desinstalador de la app está abierto. Purifex muestra un indicador
   girando y «Esperando al desinstalador…». Si el desinstalador se cierra y la app sigue
   instalada, lo dice y ofrece «Volver a intentar» o «Cancelar».
4. **«Buscando restos»**: los cuatro lugares, cada uno con su indicador o su ✓.
5. **«N restos de X»**: la lista, con lo seguro marcado. **Un botón: «Quitar N restos (tamaño)»**,
   sin otra pregunta: todo va a la cuarentena y se puede devolver.
6. **«Quitando»**: barra con «12 de 40».
7. **«Listo»**: qué se quitó, qué no y por qué, y el botón «Devolver todo». Si no se pudo quitar
   nada, es un error y no un «Listo».

## Punto de partida (medido el 2026-11-24 en el PC del autor)

- **«La app se muere».** Al confirmar «Desinstalar», el hilo de la ventana hace, uno tras otro:
  leer la lista de apps, `SeedProbe::observe` (carpeta y todas las extensiones de `Classes`),
  `remember`, **`SRSetRestorePointW`** (puede tardar desde segundos hasta un minuto), la copia del
  registro y lanzar el desinstalador (`Cleaning::uninstall`, `cleaning.rs:212`). Mientras tanto,
  nada se pinta.
- **Mientras espera al desinstalador, la ventana tartamudea.** `check_watch`
  (`core/apps.rs:344`) llama a `services.apps()` **cada 1,5 s** en el hilo de la ventana. Leer la
  lista tarda **~500 ms** (`purifex apps`: 540, 492, 505 y 535 ms), así que la ventana no responde
  un tercio del tiempo.
- **«Te pide más de una vez»**:
  1. Confirmar «Desinstalar».
  2. Las preguntas del desinstalador de la app.
  3. «¿Eliminar todo rastro?».
  4. Si falta administrador, «¿Reiniciar como administrador?» más el permiso de Windows, y
     Purifex vuelve a buscar.

  Además, el punto de restauración y la copia del registro necesitan administrador, así que sin
  él la red de seguridad falla en silencio.
- **Sin indicadores.** `purifex-ui` no tiene spinner ni barra. D.1–D.5 de `UNINSTALL_UX_PLAN.md`
  están escritas y sin empezar.
- **Al quitar**: la ventana se cierra y no se ve nada hasta el final, que se anuncia como éxito
  aunque todo falle (A.7).
- Hecho y que sirve: la búsqueda en un hilo (A.1–A.5), quitar por tramos (A.6), Fex Sonda
  (`TEST_APP_PLAN.md` T.1–T.5).

## Decisiones

| # | Decisión | Motivo |
|---|---|---|
| M1 | **Tomada (2026-11-28): sí.** **El recorrido de desinstalar siempre corre como administrador.** Si Purifex no lo es, el permiso se pide **al empezar** y no a mitad | Una sola petición de permiso. Así el punto de restauración, la copia del registro y los restos de HKLM funcionan, y el desinstalador hereda el permiso sin volver a preguntar |
| M2 | **Tomada (2026-11-28): sí.** **Sin segunda confirmación para quitar.** El botón de la lista quita lo marcado | La lista ya enseña cada resto con su evidencia, todo va a la cuarentena y «Devolver todo» lo deshace |
| M3 | **Tomada (2026-11-28): sí.** La lista tiene **un solo botón** de quitar, «Quitar N restos», que cuenta lo marcado. Desaparecen «Eliminar marcados» y «Eliminar todo rastro» | Dos botones parecidos obligan a pensar. Desmarcar es la forma de elegir |
| M4 | Preparar (sondear la app y el punto de restauración) se hace en un hilo, con el patrón de `TraceSearch`. Solo pasan a `Send + Sync` los puertos `SeedProbe` y `RestorePoints` | Son los dos que tardan. Lo mismo que U1: no se hacen `Send` todos los puertos |
| M5 | Para saber si el desinstalador terminó, se comprueba **solo la clave de la app** (`AppInventory::still_registered`), no la lista entera | Abrir una clave cuesta menos de 1 ms; leer la lista, ~500 ms |
| M6 | Las animaciones de adorno (C, E.2, E.3 y F de `UNINSTALL_UX_PLAN.md`) quedan **para después** de este plan | Primero que funcione, responda y diga la verdad |
| M7 | **Tomada y hecha (2026-11-28, `21e6005`):** parte del nombre nunca elige una app (M.0b) | Ver M.0b |
| M8 | **Tomada (2026-11-28): se quedan fuera para siempre** limpiar navegadores, borrar rastros de uso (Office, Windows) y el borrado sin recuperación, aunque Revo Free los tenga. Ya lo decidió el autor en R9 | Purifex es para desinstalar y liberar disco. Estas funciones tocan datos personales y el borrado sin recuperación no se puede deshacer, lo contrario de la cuarentena |
| M9 | **Tomada (2026-11-28):** Purifex se usa desde una copia instalada (U.1), **no** desde `target\release` | Hoy el ejecutable que usa el autor y el servidor MCP es el mismo que compila `cargo`: una compilación falla si Purifex está abierto, y la página Disco propone `target` como regenerable |
| M10 | **Tomada (2026-11-28):** M.12b va **antes** de M.7. «Acabado» significa lo que dice «Para el 2026-11-29», no todo el plan | M.12b evita quedarse en «Desinstalando» para siempre, lo más grave que queda. B.1 y U8 (M.14) son cosméticos y van al final |

## Fuera de este plan

- La desinstalación silenciosa con `QuietUninstallString` (menos clics, pero cambia lo que hace
  el desinstalador de la app). Plan aparte si el autor la quiere.
- Desinstalar varias apps a la vez (R7), el Cazador y el Monitor.
- Las reglas nuevas para restos que Revo ve y Purifex no: `TEST_APP_PLAN.md`, bloque G.

---

## Bloque 0 · La medida

### M.0 Revo, cronometrado (a mano, el autor; no bloquea)
Con Fex Sonda instalada (`fex-sonda install`), desinstálala **desde Revo** en modo Moderado y
anota, en «Estado»:
- clics, sin contar los del desinstalador;
- preguntas de Revo;
- segundos desde «Desinstalar» hasta «Finalizar»;
- cuántos restos encontró.

Después, `fex-sonda purge`. Con esto, la tabla del Objetivo deja de ser de memoria.

### M.0b Nunca otra app por parecido de nombre (urgente: va antes que todo lo demás)
**Lo que pasó** (el autor, 2026-11-24, con Fex Sonda): tras desinstalar «Fex Sonda», el asistente
pasó a ofrecer «Desinstalar y limpiar» para **«Fex Sonda Vecina»**, el control C2 de
`TEST_APP_PLAN.md`, sin decir por qué. Reproducido en solo lectura: con Fex Sonda desinstalada y la
Vecina instalada, `purifex apps traces "Fex Sonda"` responde «Restos de Fex Sonda Vecina».

**Causa:** `find` (`cleaning.rs:58`) busca primero el nombre o el id exactos y, si no los hay, se
queda con **la única app instalada cuyo nombre lo contiene**. `Cleaning::resolve` prueba primero
`find` con las apps instaladas, así que una app ya desinstalada se confunde con otra instalada que
la contiene en el nombre. Pasa en el recorrido normal: `check_watch` → `begin_finding(app.name)`.
Pasaría igual con «Zoom» y «Zoom Workplace». `find` también lo usan `forcing.rs:20` (la
desinstalación forzada podría tocar otra app) y la línea de órdenes `apps uninstall`.

1. **Decisión M7 (D), recomendada:** coincidir solo con parte del nombre **nunca elige**: es un
   error que sugiere. «No hay ninguna app que se llame «Fex Sonda». ¿Querías decir «Fex Sonda
   Vecina»? Escribe su nombre completo.» Esto cambia el test de `cleaning.rs:371` («cord» →
   Discord), que pasa a esperar el error con la sugerencia.
2. En `resolve`, el orden pasa a ser:
   1. la app instalada con ese id o ese nombre exactos;
   2. **la app recordada** (desinstalada) con ese id o ese nombre exactos, la más reciente;
   3. después, lo de hoy (la comprobación de nombres que se solapan, la recordada que lo contiene
      y la forzada).

   El paso 2 va **antes** de la comprobación de solapes. Si «Fex Sonda» está recordada, sus
   restos se buscan aunque «Fex Sonda Vecina» siga instalada: la Vecina va en `others` y las
   reglas que ya existen protegen su carpeta y sus claves (`SharedWithOtherApp`,
   `installed_there`). Añade un test que lo compruebe.
3. **Defensa en la ventana:** en `traces_found` (`core/reading.rs`), si `report.app` no es la app
   que se pidió (`model.wizard.app` o el nombre de `FindTraces`), no se enseña la lista. Se pone
   `model.error` = «No encuentro «{pedida}». La app de nombre parecido, «{otra}», sigue instalada y
   no se toca.», y el asistente queda en su paso con «Cerrar». En `traces_dialog.rs::buttons`,
   «Desinstalar y limpiar» solo aparece si `report.app` es la app del asistente.
4. **Tests:**
   - con «Fex Sonda Vecina» instalada y «Fex Sonda» recordada, `FindTraces("Fex Sonda")` da un
     informe de «Fex Sonda», con `still_installed == false`, sin la carpeta ni las claves de la
     Vecina;
   - el recorrido completo: desinstalar «Fex Sonda» lleva a sus restos, nunca a la Vecina;
   - `find(&apps, "Fex Sonda")` con solo la Vecina da el error con la sugerencia;
   - la desinstalación forzada con un nombre a medias no elige ninguna app.

**Hecho cuando:** `tools/check.ps1` en verde, y con Fex Sonda desinstalada y la Vecina instalada,
`purifex apps traces "Fex Sonda"` dice «Restos de Fex Sonda» sin nada de la Vecina. El autor lo
confirma con `tools/sonda.ps1 ciclo` y `comparar` en verde.

### M.1 `tools/respond.ps1`
1. Script de PowerShell que se engancha a un `purifex.exe` **ya abierto**
   (`-Name purifex`, el primero con ventana), o lo lanza con `-Launch "<argumentos>"`.
2. Cada 15 ms le pregunta a la ventana con
   `SendMessageTimeout(hwnd, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, 10000)` (vía `Add-Type`), durante
   `-Seconds` (120 por defecto) o hasta que se cierre.
3. Al final escribe:
   - cuántas preguntas hizo;
   - cuántas esperas pasaron de 100 ms, con su momento (ms desde el inicio);
   - las 5 peores;
   - la CPU del proceso.

   Con `-Csv <ruta>`, todas las esperas.
4. No escribe nada en el repositorio.

**Hecho cuando:** con Purifex en reposo en Apps durante 10 s no hay ninguna espera de más de
100 ms. Con `-Launch "ui --find-traces Inkscape"` se ve la espera conocida (~435 ms, A.5b).

---

## Bloque 1 · Que no se muera

### M.2 Esperar al desinstalador sin leer la lista
1. En `ports.rs`, añade a `AppInventory`:
   `fn still_registered(&self, id: &str) -> Result<bool, String>`. Responde si la clave de
   desinstalación de esa app sigue existiendo, abriendo **solo** esa clave. Mira cómo
   `apps_registry.rs` forma el `id` (`HKLM64:<subclave>` y similares) y deshazlo ahí mismo, con
   una función pura con tests.
   - Las apps de la Tienda (`store_apps.rs`) responden con su propia consulta del paquete. Si no
     hay una barata, que la función diga `Err` y `check_watch` use la lista como hoy, **solo**
     para ellas.
2. `check_watch` usa `still_registered`. La lista completa se lee **una vez**, cuando la app ya no
   está (para `model.apps`), y nunca mientras se espera.
3. `WATCH_EVERY` baja a 500 ms. Ahora es barato y se nota antes que terminó.
4. Test con el falso: mientras se espera, `apps()` no se llama ni una vez, y `still_registered` sí.

**Hecho cuando:** `respond.ps1` durante un minuto de «Desinstalando» (Fex Sonda) no ve ninguna
espera de más de 100 ms. Antes había una de ~500 ms cada 1,5 s; anota las dos cifras en el commit.

### M.3 Los indicadores
Haz **D.1** y **D.2** de `UNINSTALL_UX_PLAN.md` (el reloj y `loaders.rs`), en dos commits.

**Hecho cuando:** lo que dicen D.1 y D.2.

### M.4 «Desinstalando» con su indicador
Haz **D.3** de `UNINSTALL_UX_PLAN.md`.

**Hecho cuando:** lo que dice D.3. Además, `respond.ps1` mide la CPU con el indicador girando
durante un minuto. Si pasa del 8 % de un núcleo, haz la puerta de D.6 antes de seguir.

### M.4b El indicador de «Desinstalando», dentro de su caja (añadida en la revisión)
Con D.3 tal como estaba escrita, las rayas del indicador (radio 28, desde 15) cruzan el borde de
la caja del icono, de unos 40 de lado. En la captura `wizard waiting` parece un sol encima de la
papelera. El fallo era del plan, no de quien lo hizo.
1. En `wizard_busy.rs::waiting`, con `Busy::Spinner` el icono de la caja **no** se dibuja y en su
   lugar va `loaders::spinner` centrado en la caja con `r = 13`, así que nada sale de ella.
   Como el icono lo dibuja `dialog::draw`, añade a `DialogView` lo mínimo para no pintarlo (por
   ejemplo, `icon: ""` cuando hay `Busy::Spinner`, si `draw` ya se salta un icono vacío). Si no se
   lo salta, que lo haga.
2. «Ocultar» y «Dejar de esperar» llevan los dos el icono `x`. «Dejar de esperar» pasa a un icono
   que exista en `icons::names()` y diga «parar» (por ejemplo, `circle-stop` si existe).
3. Test: con `Busy::Spinner` no se dibuja el icono y todas las líneas del indicador quedan dentro
   de la caja.

**Hecho cuando:** en la captura `wizard waiting` el indicador gira dentro de la caja y no cruza
su borde.

### M.5 Preparar fuera de la ventana, y el paso «Preparando»
1. Parte `Cleaning::uninstall` (`cleaning.rs:212`) en tres:
   - `prepare_uninstall(&self, apps, query) -> Result<UninstallJob, String>`: busca la app y
     comprueba `protection()` y el lanzador. Es rápido.
   - `UninstallJob::run(self, step: &dyn Fn(PrepStep)) -> Prepared`, en un hilo: `observe` y el
     punto de restauración, avisando de cada paso.
   - `finish_uninstall(&mut self, prepared) -> Result<Started, String>`, en el hilo de la
     ventana: `remember`, la copia del registro y `launch`, en este orden. El punto de
     restauración sigue yendo **antes** que el desinstalador.

   Mide cuánto tarda la copia del registro. Si pasa de 50 ms, muévela también a `run`.
2. `SeedProbe` y `RestorePoints` pasan a `Send + Sync` y se guardan en `Arc`. Si sus falsos usan
   `Rc<RefCell>`, cámbialos a `Arc<Mutex>` **solo en esos dos**.
3. En el dominio, `enum PrepStep { Registry, RestorePoint }`, con su etiqueta en español.
4. Un `UninstallPrep` con `start` y `poll`, como `trace_search.rs` (hilo y `mpsc`, sin esperar
   nunca). `Services` ofrece `start_uninstall(id)` y `poll_uninstall() -> UninstallPolled`.
5. `Core::uninstalled` llama a `start_uninstall`:
   - pone `model.preparing = Some(Preparing { app, done: Vec<PrepStep> })` y abre el asistente;
   - `tick` hace el `poll`;
   - al terminar, `finish_uninstall` y sigue como hoy (`waiting`, `watching`).
6. En `wizard_dialog.rs`, el paso «Preparando» (paso 0) usa la lista de pasos de D.4:
   `Busy::Search`, generalizado a una lista de `(etiqueta, hecho)`, para que la lista de D.4
   y esta sean **una sola** forma de dibujar (DRY). Si D.4 aún no está hecha, haz aquí la
   lista genérica y D.4 la usará.
7. Tests:
   - con un `RestorePoints` falso que tarda 3 s, ningún `tick` pasa de 50 ms, `preparing` avanza y
     al final se lanza el desinstalador **después** del punto de restauración;
   - si el punto de restauración falla, se sigue igual que hoy, con el motivo en
     `safeguards_text`.

**Hecho cuando:** con Fex Sonda, `respond.ps1` desde el clic en «Desinstalar y limpiar» hasta que
se abre su desinstalador no ve ninguna espera de más de 100 ms. La captura `preparing`
(`ui_states.rs`) muestra una ✓ y un indicador.

### M.6 Juzgar fuera de la ventana
Haz **A.5b** de `UNINSTALL_UX_PLAN.md`.

**Hecho cuando:** lo que dice A.5b.

**Pausa de revisión: el autor desinstala Fex Sonda y dice si ya no «se muere».**

---

## Bloque 2 · Una sola pregunta

### M.7 El permiso, al empezar (requiere M1)
1. En el dominio, cambia el puerto `Elevation::restart_elevated(&self, resume: Option<&str>)` por
   `restart_elevated(&self, resume: Resume)`, con
   `enum Resume { Nothing, FindTraces(String), Uninstall(String /* id */) }`. Actualiza el
   adaptador (`elevation.rs`): `Uninstall(id)` relanza con `ui --uninstall <id>`.
2. En el binario (`apps/purifex/src`), `--uninstall <id>` en `UiOptions`, y
   `resume_uninstall(core, id)` como `resume_traces`, que aplica `Go(Apps)`, espera a que la lista
   esté leída, `AskUninstall(id)` y `Confirm`. La persona ya confirmó antes del permiso: **no se
   le vuelve a preguntar**.
3. En `Core::confirmed`, con `Confirm::Uninstall(id)` y `model.elevated == Some(false)`, se llama
   a `restart_elevated(Resume::Uninstall(id))` en lugar de desinstalar. Si la persona dice que no
   en Windows:
   - `model.error` = «Sin permiso de administrador no se puede hacer la copia de seguridad ni
     quitar los restos del sistema.»;
   - el diálogo sigue ahí, con el botón «Desinstalar sin limpiar a fondo», que desinstala como
     hoy, sin administrador.
4. La pregunta de desinstalar (`dialog.rs`, la de `Confirm::Uninstall`):
   - título: «Desinstalar {app}»;
   - cuerpo, cuatro líneas: «1. Copia de seguridad del registro y punto de restauración. 2. Se
     abre el desinstalador de {app}. 3. Purifex busca lo que dejó. 4. Lo quita a una cuarentena
     de la que se puede devolver.»;
   - botón principal: «Desinstalar y limpiar», con el icono `shield-check` si falta
     administrador, y debajo, en `TEXT_3`, «Windows te pedirá permiso una vez.».
5. Tests:
   - sin administrador, confirmar pide el reinicio con `Resume::Uninstall` y no lanza nada;
   - `resume_uninstall` lanza el desinstalador sin que haga falta otro `Confirm` de la persona;
   - si Windows dice que no, aparece el botón de desinstalar sin limpiar.

**Hecho cuando:** sin administrador, desinstalar Fex Sonda pide **un** permiso de Windows y ninguna
otra pregunta de Purifex hasta la lista de restos. La comprobación la hace el autor.

### M.8 Quitar sin segunda pregunta, con un solo botón (requiere M2 y M3)
1. `Action::AskClean` y `Action::AskCleanAll` desaparecen de la lista de restos y su lugar lo
   ocupa `Action::CleanChecked(name)`, que llama a `cleaned(&name, false)` directamente.
   `Confirm::Clean` y `Confirm::CleanAll` se quedan solo si algo más los usa. Si no, se borran.
   Busca todos los usos con `grep`.
2. En `traces_dialog.rs`:
   - los botones son «Cerrar» y uno principal, «Quitar {n} restos ({tamaño})», con `n` los
     marcados y el tamaño su suma;
   - con `n = 0`, el botón está apagado y dice «Marca algo para quitar»;
   - los restos que requieren administrador cuentan si Purifex lo es; si no, se ven apagados con
     «requiere administrador» (con M.7 ya no debería pasar en el recorrido).
3. El texto de antes (`CLEAN_BODY`: la cuarentena, que se puede devolver) pasa a una línea fija
   bajo la lista, en `TEXT_3`.
4. Actualiza los tests que usan `AskCleanAll` y `Confirm`. Lo que comprobaban se mantiene: lo que
   se quita, los `stuck` y las conjeturas sin marcar.

**Hecho cuando:** de la lista a «Quitando» hay **un** clic, y `check.ps1` está en verde.

### M.9 Decir la verdad cuando no se quita nada
Haz **A.7** de `UNINSTALL_UX_PLAN.md`. Su paso 1 (pedir permiso si todo requiere administrador)
ya no hace falta con M.7: hazlo solo para la búsqueda de restos que se empieza a mano, sin
desinstalar.

**Hecho cuando:** lo que dice A.7.

---

## Bloque 3 · Que siempre se vea qué pasa

### M.10 «Buscando», con sus cuatro lugares
Haz **D.4** de `UNINSTALL_UX_PLAN.md`, con la lista genérica de M.5.6.

### M.11 «Quitando», con su barra
Haz **D.5** de `UNINSTALL_UX_PLAN.md`. Además, la ventana de restos **no** se cierra al quitar: el
asistente pasa al paso 2 con la barra (hoy, `begin_removal` pone `traces_open = false` y el
asistente no lo enseña).

**Hecho cuando:** lo de D.5, y con Fex Sonda la barra se ve avanzar en la ventana real.

### M.12 «Listo», con cifras
Haz **E.1** de `UNINSTALL_UX_PLAN.md` (sin E.2 ni E.3). El botón «Devolver todo» está en este
paso, a la vista.

### M.12b Comprobar el desinstalador antes de empezar (añadida 2026-11-24)
**Lo que pasó:** el autor llegó al desinstalador de «Fex Sonda Vecina» (por el fallo de M.0b), cuyo
`UninstallString` apunta a un archivo vacío. Windows dijo «no encuentra el desinstalador», y
Purifex habría seguido en «Desinstalando» para siempre.
1. Añade al puerto `Uninstaller` `fn check(&self, app: &InstalledApp) -> Result<(), String>`. En
   `launcher.rs`: `safe_command`, y después que el programa del comando exista y no esté vacío. El
   programa es la primera parte del comando, con o sin comillas: reutiliza la función
   `command_path` de `seeds.rs` haciéndola `pub`, no la copies. Para `msiexec` y `rundll32` basta
   con que el comando esté bien formado.
2. `Cleaning::prepare_uninstall` llama a `check` **antes** de preparar nada: si el desinstalador
   no está, no se crea el punto de restauración ni se abre «Preparando».
   - Mensaje: «El desinstalador de {app} no está en su sitio ({ruta}). Puedes quitarla con la
     desinstalación forzada.».
   - En la pregunta de desinstalar, botón «Desinstalación forzada» (`AskForceUninstall(id)`).
3. Tests: con un desinstalador que no existe, se ve el error con su ruta, no se pide punto de
   restauración y no se lanza nada. Con uno de 0 bytes, lo mismo.

**Hecho cuando:** con la Vecina de Fex Sonda tal como hoy (desinstalador vacío), «Desinstalar»
dice por qué no puede y ofrece la forzada, sin abrir ventanas de Windows.

### M.13 El desinstalador se cerró, pero la app sigue
1. Cambia `Uninstaller::launch` para que devuelva un `Box<dyn Running>`, con el puerto
   `trait Running { fn finished(&self) -> bool; }`. En Windows guarda el `Child` del `cmd /C` y
   usa `try_wait`.
2. En `check_watch`: si `finished()` y la app sigue registrada **10 s después**, el asistente
   pasa a «{app} sigue instalada», con el texto «El desinstalador se cerró sin quitarla. ¿La
   cancelaste?» y los botones «Volver a intentar» (lanza otra vez) y «Cancelar» (cierra).
   - Algunos desinstaladores se copian a `%TEMP%` y relanzan: el `cmd` termina enseguida
     mientras el desinstalador real sigue. Por eso, mientras la clave exista y no hayan pasado
     esos 10 s, se sigue esperando. Si durante el tiempo de espera la clave desaparece, se sigue
     normal.
3. Tests con un falso de `Running`: terminó y la app sigue → el paso nuevo; terminó y la app no
   está → «Buscando».

**Hecho cuando:** con Fex Sonda, cancelar su desinstalador lleva a «sigue instalada» en ≤ 11 s,
y no se queda en «Desinstalando» para siempre.

### M.14 Una ventana que no salta y un fondo que no compite
Haz **B.1** de `UNINSTALL_UX_PLAN.md` (900 de ancho en todos los pasos) y la decisión **U8**:
mientras el asistente está abierto, la página de Apps no enseña `m.message` ni el panel
«Restos de …». Son dos commits.

**Pausa de revisión: el autor hace el recorrido entero.**

---

## Bloque 4 · La prueba

### M.15 El recorrido, medido (Opus y el autor)
Con Purifex **sin** administrador y Fex Sonda instalada:
1. `tools/respond.ps1 -Name purifex -Seconds 300 -Csv …` durante todo el recorrido.
2. Anota, en «Estado»: clics, preguntas de Purifex, permisos de Windows, segundos de principio a
   fin, la espera más larga y la CPU.
3. Sigue con `TEST_APP_PLAN.md` P.1–P.3: ¿Revo ve algo después de Purifex?
4. Rellena la tabla del Objetivo con las cifras reales de los dos (M.0).

**Hecho cuando:** la tabla del Objetivo tiene cifras medidas y Purifex gana o empata en cada fila.
Una fila en la que pierda se convierte en una tarea nueva, aquí.

## Orden y dependencias

```
M.0b (M7) → M.1 → M.2 → M.3 → M.4 → M.4b → M.5 → M.6 → (pausa) → M.7 (M1) → M.8 (M2, M3) → M.9
    → M.10 → M.11 → M.12 → M.12b → M.13 → M.14 → (pausa) → M.15
M.0 en cualquier momento antes de M.15.
```

Lo primero que se nota:
- tras **M.2**, la espera deja de tartamudear;
- tras **M.4**, hay un indicador girando;
- tras **M.5**, el clic ya no congela.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| El id de una app no sirve para abrir su clave (Tienda, MSI raros) | `still_registered` responde `Err` y se usa la lista solo para esa app (M.2.1) |
| Relanzar como administrador pierde el estado | `--uninstall <id>` lleva lo único que hace falta, y el recorrido empieza de cero, ya con permiso |
| Quitar sin preguntar quita algo que no debía | Solo se quita lo marcado y visto, a la cuarentena, con «Devolver todo» en el paso final (M.12) |
| El indicador gasta CPU | La puerta de D.6 (M.4) |
| Desinstaladores que se relanzan desde `%TEMP%` | La espera de 10 s con la clave todavía presente (M.13.2) |

## Estado

- 2026-11-24: plan escrito (Opus 5.5), tras la prueba del autor: «sigue siendo horrenda la
  experiencia de usuario, te pide más de una vez desinstalar, no damos retroalimentación entre
  acciones, no hay loaders, la app se muere». Faltan las decisiones M1, M2 y M3.
- 2026-11-24 · M.1 hecha (Sonnet 5.5): `tools/respond.ps1`. Release, ventana ya abierta en Apps,
  10 s: 490 preguntas, **0 esperas de más de 100 ms**, CPU 0 %. Con `-Launch "ui --find-traces
  Inkscape"`: una espera de **452 ms** a los 1,9 s (la de A.5b, M.6) más la de 375–405 ms al
  aparecer la ventana (ya conocida). Se guardan en UTF-8 con BOM `respond.ps1` y `sonda.ps1`:
  PowerShell 5.1 estropeaba los acentos.
- 2026-11-24 · M.2 hecha: `AppInventory::still_registered` (solo la clave de la app; Tienda
  responde `Err` y para ella se lee la lista cada **1,5 s**, no cada 500 ms, para no empeorarla) y
  `WATCH_EVERY` en 500 ms. Medido en release: **15 µs** preguntar por una app frente a 32 ms de la
  lista del registro sola (la lista entera con la Tienda son ~500 ms, la cifra del plan). Test: la
  lista no se lee ni una vez mientras se espera. **Falta** `respond.ps1` durante un minuto de
  «Desinstalando» en la ventana real: exige pulsar en la ventana y lo hace el autor.
- 2026-11-24 · M.3 hecha (D.1 y D.2): reloj `clock` y `loaders.rs` (spinner, barra, anillo, ✓ y puntos), con `Canvas::line_w` y `Anims::follow`.
- 2026-11-24 · M.4 hecha (D.3): indicador alrededor del icono en «Desinstalando», texto corto y «Esperando al desinstalador» con puntos; dibujo de lo ocupado en `wizard_busy.rs`. Captura `waiting` revisada. Antes: `DialogView` ganó `Default` y sus tipos se movieron a `dialog_view.rs` (`dialog.rs` pasaba de 400 líneas). **Falta medir la CPU** con el indicador girando un minuto (puerta de D.6): hace falta la ventana real esperando a un desinstalador, lo hace el autor con `tools/respond.ps1 -Seconds 60`.
- 2026-11-24 · M.5 hecha: `Cleaning` parte desinstalar en `prepare_uninstall` / `UninstallJob::run`
  (observar la app y el punto de restauración, en un hilo) / `finish_uninstall` (recordar, copiar el
  registro y abrir el desinstalador). La copia del registro tarda 26–60 ms (normal ~30): se queda en
  la ventana. **Otro bloqueo que el plan no tenía:** `uninstall_app` leía primero la lista entera de
  apps (~500 ms) en el mismo clic; `start_uninstall` recibe la app que la ventana ya muestra.
  El asistente sale al instante en «Preparando» con la lista de partes (`Busy::Checklist`, que D.4
  usará tal cual). Si otra preparación está en marcha, se rechaza. El lote (varias apps) y la línea
  de órdenes siguen por `uninstall_app`, sin cambios. Test con un punto de restauración de 800 ms:
  ningún `tick` pasa de 50 ms y el desinstalador se abre solo después. Captura `preparing` revisada.
  **Falta `respond.ps1` con Fex Sonda en la ventana real** (hay que pulsar): lo hace el autor.
- 2026-11-24 · M.6 hecha (A.5b): las reglas juzgan en el hilo de la búsqueda (`judge` y
  `merge_logged` son funciones puras; los registros de instalación y el modo se leen antes).
  `apps traces` de DBeaver e Inkscape idénticos byte a byte. `respond.ps1` con `ui --find-traces`:
  Inkscape **pasa de una espera de 452 ms durante la búsqueda a ninguna** (máximo 18 ms);
  DBeaver igual (máximo 15 ms). Solo queda la de 314–358 ms al aparecer la ventana (ya conocida).
  **Pausa de revisión del bloque 1: el autor desinstala Fex Sonda y dice si ya no «se muere».**
- 2026-11-24 · **Revisión de M.1–M.6** (Opus 5.5), sobre `0e6dcb8`:
  - `tools/check.ps1` en verde: **707 tests, 0 fallos**. CI en verde en cada commit que terminó;
    los runs cancelados se reemplazaron por el push siguiente.
  - **A.5b no cambia el resultado:** `apps traces` de DBeaver (25 líneas), Inkscape (1591) y
    Fex Sonda (11) son idénticas byte a byte entre `882e729` y `0e6dcb8`. Compilado y comparado
    por separado.
  - **Ventana real, medida otra vez** con `tools/respond.ps1 -Launch "ui --find-traces <app>"`:
    Inkscape, peor espera durante la búsqueda **14 ms**, y DBeaver **13 ms**. Solo queda la de
    260–310 ms al aparecer la ventana, que ya existía. Se confirma lo que dijo Sonnet.
  - **Código:**
    - M.2: `still_registered` abre solo la clave de la app, no acepta subclaves con `\`, y las
      apps de la Tienda caen a la lista cada 1,5 s.
    - M.5: el punto de restauración sigue yendo antes del desinstalador, un hilo que muere se
      avisa como error, no se solapan dos preparaciones y la ventana oculta sigue oculta.
    - A.5b: buscar y juzgar ocurren en el mismo hilo, con una sola `judge` pura.
    - Correcto.
  - **Detalle menor, sin tarea:** `Core::uninstalled` toma la app de `model.apps`. Si la lista
    se está releyendo (`apps = None` justo después de quitar restos), un «Desinstalar» en ese
    instante dice «Esa app ya no está en la lista». Es raro, porque la lista vuelve enseguida.
  - **Mal:** el indicador de «Desinstalando» se sale de la caja del icono, por un fallo del plan
    (D.3). Nueva tarea **M.4b**. «Buscando» aún no tiene indicador: es M.10, como estaba previsto.
  - **Sin probar por Opus** (hace falta administrador y pulsar en la ventana): el recorrido real
    con Fex Sonda, la CPU con el indicador girando (puerta de D.6) y `respond.ps1` desde el clic
    hasta que se abre el desinstalador. Es la pausa de revisión del bloque 1, para el autor.
- 2026-11-24 · **Fallo grave encontrado por el autor con Fex Sonda:** tras desinstalarla, Purifex
  ofreció desinstalar «Fex Sonda Vecina», sin explicación. Causa: buscar por parte del nombre
  (`find`). Reproducido en solo lectura. Nueva tarea **M.0b**, la primera. El control C2 de la app
  de prueba sirvió para esto en su primera prueba real. Mientras no esté hecha, no pulses
  «Desinstalar y limpiar» si el asistente nombra una app distinta de la que desinstalaste.
- 2026-11-24 · El autor: «Windows no encuentra el desinstalador». Era el de «Fex Sonda Vecina»
  (`vecina.exe`, de 0 bytes), al que llegó por el fallo de M.0b. Purifex no comprueba el
  desinstalador antes de lanzarlo: nueva tarea **M.12b**. El archivo vacío de la Vecina venía de
  `TEST_APP_PLAN.md` (T.2), corregido allí con T.6.
- 2026-11-28 · M.0b hecha (Sonnet 5.5, `21e6005`): parte del nombre nunca elige una app; la
  recordada con el nombre exacto va antes que los solapes, y la ventana no enseña restos de otra
  app. Falta que el autor la confirme con `tools/sonda.ps1 ciclo` y `comparar`, en la pausa de
  abajo.
- 2026-11-28 · El autor delega las decisiones (Opus 5.5): M1, M2 y M3 aceptadas; M8, M9 y M10
  nuevas. El plan sigue en «Para el 2026-11-29».
- 2026-11-29 · U.1 hecha (Sonnet 5.5): `tools/install.ps1`, con `-Remove`. Comprobado en el PC:
  el acceso directo de Inicio abre la copia (`Programs\Purifex`); con ella abierta, instalar y
  quitar avisan con el proceso y no cambian nada; `cargo build --release` compila con ella abierta;
  `-Remove` deja los datos. `respond.ps1`, 8 s en reposo: 0 esperas de más de 100 ms. **Añadido:**
  el programa es de consola y el acceso directo abría una consola vacía al lado; la ventana cierra
  ahora la consola que sea solo suya (`close_own_console`), y la de un terminal se queda.
  Reiniciar como administrador ya usaba `current_exe`.
- 2026-11-29 · M.4b hecha: indicador de radio 13 dentro de la caja, que no dibuja icono mientras
  gira; «Dejar de esperar» usa `circle-stop` (no estaba en el repo: añadido de Lucide). Test de las
  12 rayas dentro de la caja y captura `wizard waiting` revisada.
- 2026-11-29 · M.12b hecha: `Uninstaller::check` solo mira. Falla si el programa, dado con su ruta
  completa, no está o está vacío; `msiexec`, `rundll32`, un nombre sin ruta y lo que no se puede
  mirar los decide Windows. Se comprueba **al pedir** desinstalar (la pregunta dice por qué no y
  ofrece «Desinstalación forzada») y otra vez en `prepare_uninstall`, antes del punto de
  restauración (lote, línea de órdenes). **Sin probar en la ventana real** (hay que pulsar, con una
  Vecina de desinstalador vacío o borrado).
- 2026-11-29 · M.13 hecha, **con dos cambios sobre lo escrito** (para que Opus los revise). M.13.1
  pedía seguir solo el `cmd /C` con `try_wait`. Un desinstalador NSIS se copia a `%TEMP%`, lanza la
  copia y termina: con la copia aún en pantalla, a los 10 s Purifex habría dicho que se canceló.
  1. En Windows se sigue el proceso **y lo que lanza**, con un job object sin límites
     (`process_tree.rs`). Test real: un `cmd` que deja otro programa vivo no cuenta como terminado.
  2. Con «{app} sigue instalada» en pantalla, **se sigue mirando**: si la app desaparece después
     (un proceso fuera del job, como el que Windows eleva), pasa a buscar los restos.

  «Cancelar» (o cerrar el asistente) deja de esperar. En un lote no cambia nada. **Sin probar en la
  ventana real.** El desinstalador de Fex Sonda no pregunta nada, así que no se puede cancelar; la
  Vecina de T.6 sí vale: avisa y se cierra sin quitarse.
- 2026-11-29 · M.7 hecha: `Resume` en el puerto de elevación, `ui --uninstall <id>` y la pregunta
  de cuatro líneas («Desinstalar y limpiar», escudo y «Windows te pedirá permiso una vez»). Si se
  rechaza el permiso, la pregunta sigue y ofrece «Desinstalar sin limpiar a fondo». **Decisión
  añadida:** `ui --uninstall` solo confirma solo si ya es administrador; sin permiso enseña la
  pregunta, así que arrancar el programa con esa orden nunca desinstala por sí mismo. Una app
  protegida o sin desinstalador no llega a pedir permiso. El lote y la línea de órdenes no cambian.
  **Sin probar en la ventana real** (el permiso de Windows lo comprueba el autor). Caso no
  cubierto: si se eleva con **otra** cuenta de administrador, las apps instaladas solo para el
  usuario no estarán en su lista, y se dirá que la app ya no está.
- 2026-11-29 · M.8 hecha: un solo botón, «Quitar {n} restos ({tamaño})», o «Marca algo para
  quitar» apagado. Se borran `AskClean`, `AskCleanAll`, `Confirm::Clean` y `CleanAll`. Sin
  administrador, lo que lo necesita sale apagado, no se puede marcar, no cuenta y **no se quita**
  (`Model::can_remove`, la misma regla en la ventana y al quitar). La nota de la cuarentena queda
  fija bajo la lista. Los tests que usaban «todo» comprueban lo mismo marcándolo todo. Captura
  `wizard review` revisada.
- 2026-11-29 · M.9 hecha (A.7), **ajustada a lo que dejaron M.8 y M.7** (para que Opus lo revise):
  - Si no se quita nada, no hay «Listo»: la lista sigue abierta, con sus marcas, y su texto dice
    «Problema: No se pudo quitar ningún resto de {app}: {motivo}». «Borrar al reiniciar» pasa a
    estar también en la lista (antes solo en el paso final, que ahí ya no sale).
  - Todo requiere administrador: como esas filas ya no se marcan (M.8), el botón principal es
    «Reiniciar como administrador», y `cleaned` pregunta lo mismo por si llega por otro camino.
  - «Ya se intentó con todos» **no existe**: con un solo botón, pulsar otra vez reintenta (quizá
    ya se cerró el programa) y vuelve a decir el motivo. Nunca «ningún resto marcado».
  - **Sin probar en la ventana real** con restos que de verdad pidan administrador.
- 2026-11-29 · M.10 hecha (D.4) sobre la lista genérica de M.5: los cuatro lugares, cada ✓ crece
  al llegar (con `follow`, para que los ya hechos no salgan encogidos). Captura `wizard finding`
  revisada.
- 2026-11-29 · M.11 hecha (D.5): al quitar, el asistente sigue en pantalla, en el paso 3, con la
  barra y «8 de 14 · 512 MB», sin botones; si no había asistente, se abre. Un diálogo sin botones
  ya no reserva su fila. Captura `wizard removing` revisada. `respond.ps1` con
  `ui --find-traces Inkscape`, 15 s: la única espera de más de 100 ms es la conocida al aparecer
  la ventana (349 ms a los 9 ms); buscando, el máximo es 21 ms. CPU de esos 15 s, 20 % de un
  núcleo **con la búsqueda dentro**: no sirve para la puerta de D.6, que sigue pendiente (hay que
  pulsar). **Sin probar:** la barra avanzando en la ventana real.
- 2026-11-29 · M.12 hecha (E.1): `Wizard.done` guarda cifras (`Removed`) y el final dice «14 restos
  a la cuarentena (642 MB), 2 no se pudieron quitar», nunca «liberados» (U6). «Devolver todo» está
  en ese paso. Añadido al texto de E.1 el tamaño, que es la cifra que pide M.12. Captura
  `wizard done` revisada.
- 2026-11-29 · M.14, primera parte (B.1): todos los pasos del asistente miden 900, con una sola
  constante y un test que los recorre.
- 2026-11-29 · M.14, segunda parte (U8): con el asistente abierto, la página de Apps no dibuja el
  aviso ni el panel «Restos de …»; al ocultarlo vuelven, con «Dejar de esperar». Capturas de los
  siete pasos revisadas juntas.
- 2026-11-29 · **La tabla de «Lo hace Sonnet» está hecha** (U.1 a M.14), una tarea por commit
  (M.14 en dos). `tools/check.ps1` en verde en cada una. Queda lo del autor: la pausa con Fex
  Sonda, M.0, M.15 con P.1–P.3 y las pasadas como administrador. **Sin probar en la ventana real
  nada que exija pulsar o ser administrador:** el permiso de M.7, M.12b con una app real, M.13 con
  la Vecina, la barra de M.11 avanzando y la CPU con un indicador girando (puerta de D.6).
  **Pendiente de revisión de Opus:** los cambios sobre lo escrito en U.1, T.6, M.13 y M.9.
- 2026-11-29 · **Fallo grave visto por el autor** al forzar la Vecina: «no se pudo quitar su
  entrada del registro: lugar o tamaño no permitido». `InstalledApp::registry_key` da la ruta con
  nombres largos (`HKEY_LOCAL_MACHINE\…`) y `registry_write` solo aceptaba `HKLM` y `HKCU`: la
  desinstalación forzada **nunca funcionó con el almacén real** (sus tests usan uno falso), ni
  «abrir en el editor del registro». Arreglado: acepta también los nombres largos, con las mismas
  reglas. Test nuevo con el registro real y la ruta que da la propia app (sin el arreglo falla con
  el mismo mensaje). La Vecina no se había tocado. **Quedan sin hacer:** sin administrador,
  forzar una app de `HKLM` dirá «requiere administrador» sin ofrecer reiniciar; y el aviso rojo de
  la página titula «No se pudo leer» también cuando falla una acción.
- 2026-11-29 · Corregidos los dos que quedaban (el autor: «adelante»). Forzar una app de todo el
  equipo (`HKLM`) sin ser administrador pide el permiso con la regla de M.7
  (`Resume::ForceUninstall`, `ui --force-uninstall`, que solo confirma si ya es administrador); si
  se rechaza, dice que no se cambió nada. Las del usuario no lo piden. El aviso rojo, común a todas
  las páginas, titula «Algo no salió bien». **Sin probar** el permiso de Windows en la ventana real.

## Para el 2026-11-29 (manda sobre «Orden y dependencias»)

**Objetivo del día:** que el autor pueda **usar** Purifex a diario y desinstale sus apps con él en
vez de con Revo. «Acabado» es la lista de abajo con su «Hecho cuando» y el CI en verde, más la
pasada final del autor. Lo que queda fuera de «Acabado» está al final.

### Lo hace Sonnet, en este orden (un commit por tarea)

| # | Tarea | Por qué ahora |
|---|---|---|
| 1 | **U.1** Una copia instalada (abajo) | Para empezar a usarlo hoy, sin pelearse con `cargo` |
| 2 | **M.4b** El indicador dentro de su caja | Se ve mal en cada desinstalación |
| 3 | **T.6** de `TEST_APP_PLAN.md`: la Vecina avisa | Hace falta para la pausa del autor (C2) |
| 4 | **M.12b** Comprobar el desinstalador antes de empezar | Sin esto, «Desinstalando» puede no acabar nunca |
| 5 | **M.13** El desinstalador se cerró, pero la app sigue | El mismo problema, cuando el usuario cancela |
| 6 | **M.7** El permiso, al empezar (M1) | Una sola petición de permiso |
| 7 | **M.8** Quitar con un solo botón (M2, M3) | Un clic de la lista a «Quitando» |
| 8 | **M.9** Decir la verdad cuando no se quita nada | Que «Listo» no mienta |
| 9 | **M.10** «Buscando», con sus cuatro lugares | Cada espera, con su indicador |
| 10 | **M.11** «Quitando», con su barra | Igual |
| 11 | **M.12** «Listo», con cifras y «Devolver todo» | Igual |
| 12 | **M.14** 900 de ancho y fondo quieto (B.1, U8) | Cosmético, por eso el último |

Tras cada tarea que toca la ventana: capturas de `ui_states` revisadas y, si se puede sin pulsar,
`tools/respond.ps1`. Si una tarea se atasca más de una hora, se anota en «Estado» y se pasa a la
siguiente que no dependa de ella (2–5 no dependen de 6–8).

### U.1 Una copia instalada para usar (M9)
1. `tools/install.ps1`:
   - compila `cargo build --release -p purifex`;
   - copia `target\release\purifex.exe` a `%LOCALAPPDATA%\Programs\Purifex\purifex.exe`. Si la
     copia falla porque Purifex está abierto (la ventana o el servidor MCP de un cliente de IA),
     lo dice así, con el nombre del proceso, y **no** lo mata;
   - crea o actualiza el acceso directo `Purifex` en el menú Inicio del usuario
     (`%APPDATA%\Microsoft\Windows\Start Menu\Programs\Purifex.lnk`, con `WScript.Shell`), que abre
     la ventana;
   - al final escribe la ruta instalada y la orden para el MCP:
     `claude mcp add --scope user purifex -- "<ruta>" mcp`.
   - Sin administrador, sin registrarse en «Aplicaciones instaladas» y sin desinstalador: es una
     copia de un solo archivo (KISS). Quitarla es borrar la carpeta y el acceso directo, y el
     script lo dice con `-Remove`.
2. El script se guarda en UTF-8 con BOM, como `respond.ps1` (PowerShell 5.1 y los acentos).
3. `README.md`: la sección de uso empieza por `tools/install.ps1`, y la orden del MCP apunta a la
   copia instalada, no a `target\release`. Lo mismo en `docs/DISK_CLEANER_PLAN.md` (5.3) si cita
   `target\release`.
4. Comprueba que «Reiniciar como administrador» relanza la copia instalada (usa `current_exe`, en
   `elevation.rs`), no la de `target`.

**Hecho cuando:** con Purifex cerrado, `tools/install.ps1` deja el acceso directo en Inicio y abre
la copia nueva; con la copia abierta, avisa sin romper nada; y `cargo build --release` funciona
con la copia instalada abierta.

### Lo hace el autor (cuando le venga bien, con la copia de U.1 y como administrador)
1. **Pausa del bloque 1 y M.0b**, tras la tarea 3: `tools/sonda.ps1 ciclo` y `comparar` en verde,
   y desinstalar Fex Sonda desde la ventana: ¿ya no «se muere»? ¿Nunca nombra a la Vecina?
2. **M.0**, en cualquier momento: Revo con Fex Sonda, cronometrado.
3. **M.15 y P.1–P.3**, al acabar la tabla de arriba: el recorrido completo medido. Opus lee los
   CSV de `respond.ps1` y rellena la tabla del Objetivo. Cada fila en la que Purifex pierda pasa a
   ser una tarea aquí.
4. **Pasadas como administrador** que siguen abiertas en `REVO_PARITY_PLAN.md`: punto de
   restauración real (sale solo con M.7), borrar al reiniciar, una entrada de `HKLM` en Arranque y
   el `Temp` real en Limpieza.

### Fuera de «Acabado» (no bloquea usarlo)
- El bloque G de `TEST_APP_PLAN.md` (reglas nuevas con lo que Revo vea en apps reales): se abre
  con lo que salga de M.15, app a app, mientras se usa.
- La desinstalación silenciosa, las animaciones de adorno (M6) y lo que deja fuera M8.
- Disco 1.6 (la ventana se traba durante el análisis) sigue en `DISK_CLEANER_PLAN.md`, con su
  orden.
