# Purifex

Una app de Windows para desinstalar programas sin dejar restos, limpiar la basura de Windows, ver qué ocupa el disco y revisar lo que arranca con el sistema. Gratuita, de código abierto, sin telemetría y sin proceso residente.

> **Primera versión.** Purifex borra cosas de tu PC: lee antes qué toca y cómo se deshace.

## Instalar

Con [Fexarium](https://github.com/israelazt/fexarium), que descarga, comprueba y actualiza las apps de la familia. En PowerShell:

```powershell
irm https://raw.githubusercontent.com/israelazt/fexarium/main/install.ps1 | iex
```

Después, en una terminal nueva:

```powershell
fexarium install israelazt/purifex --yes
```

Queda «Purifex» en el menú Inicio y la orden `purifex` en la terminal. Se actualiza con `fexarium update purifex` y se quita con `fexarium uninstall purifex` (tus datos se quedan; con `--purge`, van a la Papelera). Necesitas Windows 10 versión 2004 o posterior.

Los programas no están firmados: si bajas el `.zip` a mano, Windows SmartScreen puede avisar.

## Qué toca y cómo se deshace

- **Desinstalar** abre el desinstalador oficial de cada app. La desinstalación forzada, para las que no tienen uno que funcione, quita la app sin él.
- **Los restos y la basura de Windows** no se borran al momento: pasan a una cuarentena desde la que se pueden devolver.
- **La cuarentena no es para siempre.** Pasados 7 días, Purifex borra de forma definitiva lo que siga ahí, y también cuando la vacías tú. Está en el mismo disco, así que el espacio se libera entonces.
- **El análisis de disco** y la lista de drivers solo leen.
- **Administrador:** Purifex se abre sin él y lo pide cuando algo lo necesita.
- **Tus datos** (cuarentena, registros, análisis) se guardan en `%LOCALAPPDATA%\Fexarium\Purifex`. Nada sale de tu PC.

## Compilar

```
cargo build --release
target\release\purifex.exe help
```

Para usar la copia compilada: `powershell -ExecutionPolicy Bypass -File tools/install.ps1` (se quita con `-Remove`). Antes de cada commit: `powershell -File tools/check.ps1` (formato, clippy sin avisos y tests, guardas incluidas). `tools/ship.ps1 -Message "..."` hace el commit y el push solo si todo está en verde. Para contribuir, lee `CONTRIBUTING.md`.

Una versión se publica con una etiqueta `v<versión>`: `tools/package.ps1` arma el paquete de `fexarium.json` y `tools/check_install.ps1` lo prueba.

## Órdenes

| Orden | Hace |
|---|---|
| `purifex scan [--json] [--all]` | Lista los dispositivos y sus drivers (solo lectura, ~200 ms) |
| `purifex watch [--now] [--seconds N]` | Espera a `League of Legends.exe`, graba una muestra por segundo y resume con pistas |
| `purifex sessions [--json]` | Lista las grabaciones, la más nueva primero |
| `purifex analyze [nombre] [--json]` | Analiza una grabación (por defecto, la última) |
| `purifex compare [antes después] [--json]` | Compara dos partidas (por defecto, las dos últimas): qué mejoró, qué empeoró y qué quedó igual |
| `purifex fixes` · `purifex fix apply ID [--yes]` · `purifex fix undo N [--yes]` · `purifex history` | Arreglos: se proponen solo con una partida medida que los justifique, se explican, se anotan y se deshacen. Sin `--yes` solo dicen qué harían |
| `purifex ui [--screenshot ARCHIVO.png]` | Abre la interfaz (o la guarda como imagen) |
| `purifex disk scan [--root CARPETA] [--json]` | Qué ocupa el disco, por carpetas y por categorías (solo lectura; cada análisis completo se guarda) |
| `purifex mcp` | Servidor MCP para tu IA (lo lanza tu cliente, no se usa a mano) |
| `purifex help` | La ayuda |

Las grabaciones quedan en la carpeta `sessions` de tus datos (un CSV por partida).

## Qué ocupa el disco

La página **Disco** (o `purifex disk scan`) recorre el disco del sistema en un minuto o algo más, según el equipo. Cuenta bytes en disco, cada archivo una vez, no sigue enlaces de carpetas ni descarga lo que solo está en la nube, y dice cuánto queda sin explicar y qué carpetas no pudo leer (sin administrador, algunas no se pueden). **No borra ni cambia nada.**

«Por categoría» muestra solo lo que reconoce con prueba (un `target` exige `Cargo.toml` al lado y `CACHEDIR.TAG` dentro; el nombre solo no basta) y de quién es: se puede regenerar, son tus archivos, es de Windows o solo se muestra. Lo que no está en ninguna categoría no se ha reconocido: no significa que se pueda quitar. Lo que se puede liberar puede ser menos que lo mostrado, porque hay archivos compartidos entre carpetas.

Cada análisis completo se guarda en la carpeta `disk` de tus datos (se conservan los 20 últimos). Guarda nombres y tamaños de carpetas, no el contenido de ningún archivo.

## Preguntarle a tu IA (MCP)

Tu IA puede leer el último análisis guardado y decirte qué podrías quitar. Es de **solo lectura**: no puede borrar, ni analizar el disco.

> **Privacidad:** las rutas que la IA consulte, que pueden incluir tu nombre de usuario y nombres de proyectos, llegan al proveedor del modelo que uses.

1. Instala Purifex y haz un análisis (botón «Analizar disco»).
2. Añade el servidor a tu cliente, con la ruta del programa instalado. Con Claude Code y Fexarium:

   ```
   claude mcp add --scope user purifex -- "C:\Users\<tú>\AppData\Local\Fexarium\apps\purifex\current\purifex.exe" mcp
   ```

   Para otro cliente: el comando es `purifex.exe` y su único argumento, `mcp` (entrada y salida estándar).
3. Pregunta: «Usa Purifex: ¿por qué está lleno mi disco y qué podría quitar?».

Antes de quitar algo, comprueba la respuesta en la página Disco y cierra los programas que lo usen. Cierra tu cliente de IA antes de actualizar Purifex: mientras tenga el servidor abierto, el programa está en uso.

## Más

- `ARCHITECTURE.md`: las capas y las reglas.
- `CONTRIBUTING.md`: qué debe pasar antes de un cambio y las reglas de diseño (KISS, DRY, SOLID).
- `docs/RELEASE_PLAN.md`: lo que falta para publicar la primera versión.
- `docs/DISK_CLEANER_PLAN.md`: el plan de la parte de disco.
- `docs/DESIGN.md`: el diseño de la interfaz (referencia en `design/screen.png`, iconos Lucide).

## La interfaz

`purifex ui` abre una ventana **nativa** (Win32 + Direct2D, iconos Lucide): un solo proceso, ~48 MB y 0 % de CPU cuando no la tocas. No usa navegador ni servidor local. Con `--screenshot` guarda la misma pantalla como PNG, que es como se comprueba el diseño.
