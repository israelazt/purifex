# Purifex · Petición de revisión: arreglos, Bluetooth y MCP (2026-12-04)

> Escrito por Sonnet para que Opus lo revise. El autor quiere ese criterio **antes** de seguir
> cambiando código.

## Qué se te pide

1. Revisar los commits hechos tras `DIAGNOSIS.md` (`ad7227a..HEAD`), sobre todo lo que borra,
   escribe en el registro o lanza programas.
2. Revisar el **arreglo de los dos adaptadores Bluetooth** (`b826ac3`): ¿es seguro ofrecerlo así?
3. Diseñar las **recomendaciones por MCP** y decir en qué orden hacerlas.
4. Entregar `docs/REVIEW.md`: hallazgos por gravedad, tareas atómicas con su «hecho cuando», qué
   entra en la 0.1.1 y un plan del MCP. **No cambies código.**

## Cómo trabajar

- Solo lectura. No desinstales, no limpies, no apliques arreglos (`fix apply`, `fix undo`) ni
  ejecutes `pnputil` para cambiar nada. `purifex fixes` y `apps quarantine` ya solo leen.
- Pregunta antes de compilar: la verificación completa carga la PC del autor.
- Repositorio público: sin datos personales.
- Lee `ARCHITECTURE.md`, `DIAGNOSIS.md` (su sección 7 dice lo hecho y lo pendiente),
  `RELEASE_PLAN.md`, `E2E_LOG.md`, `ELEVATED_HELPER_PLAN.md`, `DISK_CLEANER_PLAN.md` (D3, D4 y
  bloque 5) y la skill `fexarium-rust`.

## Estado

- Publicada la 0.1.0, que falla en su recorrido principal; sigue en el catálogo de Fexarium.
- **17 commits locales sin subir**, cada uno con `tools/check.ps1` en verde antes de guardarse.
- **Nada de lo posterior al diagnóstico se ha probado en la ventana.**

## 1. Arreglos tras el diagnóstico

| Commit | Qué | Dónde mirar con lupa |
|---|---|---|
| `9aa13ec` | Un punto de restauración cada 30 min; lote fuera del hilo | `cleaning/uninstalling.rs`, `core/batch.rs`: cancelar mientras prepara |
| `83c4309` | La cabecera ya no dice «Solo lectura» | Que no prometa de más |
| `2aa75f6` | Forzar deja desmarcada la carpeta grande o del perfil | `worth_a_look.rs`: `AppData` queda fuera de «perfil». `was_forced` lo deduce del texto guardado en el historial |
| `a5419ec` | Entradas del `PATH` como restos | `path_entries.rs`, `registry_write.rs` (admite `HKCU\Environment`, de un nivel) y el aviso `WM_SETTINGCHANGE` desde el hilo de la ventana |
| `d37cd24` | Reinicio como administrador sin consola | |
| `fa204c0` | Desinstaladores sin `cmd`; los de `HKCU` sin elevar | `launcher.rs`, `uninstall_command::split`, `as_the_person.rs` (**nunca ejecutado**: su test es `#[ignore]` y pide administrador). Un nombre sin ruta que no se encuentra vuelve a pasar por `cmd` |
| `f5d7b37`, `5e801e7` | La cuarentena avisa antes; leerla no borra; en la ventana borra aparte | `quarantine.rs` (`discard`, carpeta `discarded`): el historial dice «borrado» antes de que termine |

Pendiente de `DIAGNOSIS.md`: devolver restos sigue en el hilo de la ventana (P2.3), CPU con el
indicador girando (P2.4), cerrar en menos de 10 s (P2.5), auxiliar elevado (P2.7, solo plan).

## 2. Bluetooth

### El caso real (2026-12-04)

Dos adaptadores por USB; uno en error (código 31). El registro de sistema repite en cada
arranque `BTHUSB 6: Compatible solo con un adaptador Bluetooth a la vez`. `purifex fixes` ya
ofrece las dos salidas. El autor quiere que **Purifex lo solucione**.

### Cómo está hecho

- `domain/bluetooth.rs`: radios = clase `Bluetooth` en bus `USB` o `PCI`; si una funciona y otra
  está en fallo, se ofrecen «apagar la que funciona» y «apagar la que falla». El id lleva las dos.
- `platform/fixes/bluetooth.rs`: `pnputil /disable-device`, luego `/restart-device` de la que
  queda; deshacer, `/enable-device`. El estado se lee de la lista de dispositivos (código 22).
- `core/fixing.rs`: sin permiso, la ventana se reinicia elevada y sigue (`--apply-fix`,
  `--undo-fix`).

### Dudas y fallos que ya veo

- **Nunca se ha apagado ni encendido un adaptador con este código.**
- Si `pnputil` responde 3010 (termina al reiniciar), la relectura puede ver el adaptador
  encendido y el `Fixer` intentará dejarlo como estaba, con un mensaje confuso.
- Tras apagar el que funciona **no se comprueba que el otro arranque**: el usuario puede quedarse
  sin Bluetooth. ¿Comprobar y deshacer solo, o avisar y esperar al reinicio?
- No se detecta si el teclado o el ratón van por Bluetooth; solo se avisa en el texto.
- La orden que imprime `purifex fixes` lleva `|` y `&` **sin comillas**: pegada en una consola se
  rompe. Falta entrecomillar o acortar el id.
- La regla toma cualquier código de fallo, no solo el 31, y no usa el evento `BTHUSB 6` como
  prueba.
- La página Arreglos lee ahora los dispositivos en el hilo de la ventana (unos 200 ms).
- Un radio en otro bus (UART, ACPI) no se ve.

## 3. MCP

### Lo que pide el autor

Que ayude a decidir **qué apps quitar, qué carpetas borrar y qué apagar del arranque**, y a
**resolver problemas de drivers**.

### Lo que hay

`purifex mcp` con `disk_overview`, `disk_folder`, `list_unresolved_devices`, `submit_candidate` y
`list_candidates`. Nada de apps ni de arranque. Nunca se ha probado desde un cliente de IA. El
README no menciona las herramientas de controladores.

### Propuesta que se le hizo

Purifex da hechos, la IA recomienda y el usuario aplica en Purifex; el MCP no cambia nada (D3).

| Herramienta | Datos |
|---|---|
| `apps_overview` | Tamaño, editor, fecha, si arranca con Windows, si está protegida; después, último uso |
| `disk_cleanable` | Carpetas grandes por categoría: lo que se regenera frente a datos del usuario |
| `startup_overview` | Qué ejecuta, de qué app, activo o no, si requiere administrador |
| `device_diagnosis` | El código de error en palabras, controlador, eventos recientes y choques |

Opciones para ver las recomendaciones: **A**, solo en el chat; **B** (recomendada), la IA guarda
una sugerencia con motivo y aparece en la ventana, sin marcar, descartando lo protegido o
inexistente. **El autor aún no ha elegido A o B, ni si quiere el dato de último uso.**

### Preguntas

- ¿Hasta dónde deben llegar los hechos y qué reglas deben ser de Purifex, sin IA?
- Privacidad: nombres de apps y rutas llegan al proveedor del modelo. ¿Qué se omite?
- Los nombres vienen del registro: ¿cómo evitar que un texto hostil dirija a la IA?
- Último uso: ¿qué fuente es fiable sin permisos? Comprobarlo antes de prometerlo.
- El último análisis de disco guardado puede estar viejo: ¿cómo decirlo?

## 4. Decisiones que esperan al autor

Quitar la 0.1.0 del catálogo, subir los commits (antes dejar genéricos los documentos que nombran
sus apps y su equipo, incluido este) y cuándo etiquetar la 0.1.1 (`RELEASE_PLAN.md`, R0).
