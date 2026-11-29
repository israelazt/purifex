# Purifex

Una app de Windows que mide qué limita el rendimiento de tu PC (y, más adelante, arregla lo que se pueda con evidencia y sin dejar nada sin deshacer). Gratuita, sin telemetría, sin proceso residente.

## Compilar y ejecutar

Para usarlo, instala una copia (sin administrador):

```
powershell -ExecutionPolicy Bypass -File tools/install.ps1
```

Compila, copia `purifex.exe` a `%LOCALAPPDATA%\Programs\Purifex\` y deja «Purifex» en el menú Inicio. Para actualizarla, ejecútalo otra vez con Purifex cerrado. No aparece en «Aplicaciones instaladas»: se quita con `tools/install.ps1 -Remove`, que borra el programa y el acceso directo (lo que Purifex guarda en `%LOCALAPPDATA%\Purifex\`, la cuarentena incluida, se queda).

Para desarrollar:

```
cargo build --release
target\release\purifex.exe help
```

Antes de cada commit: `powershell -File tools/check.ps1` (formato, clippy sin avisos y tests, guardas incluidas). `tools/ship.ps1 -Message "..."` hace el commit y el push solo si todo está en verde. Para contribuir, lee `CONTRIBUTING.md`.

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

Las grabaciones quedan en `%LOCALAPPDATA%\Purifex\sessions\` (un CSV por partida).

## Qué ocupa el disco

La página **Disco** (o `purifex disk scan`) recorre el disco del sistema en un minuto o algo más, según el equipo. Cuenta bytes en disco, cada archivo una vez, no sigue enlaces de carpetas ni descarga lo que solo está en la nube, y dice cuánto queda sin explicar y qué carpetas no pudo leer (sin administrador, algunas no se pueden). **No borra ni cambia nada.**

«Por categoría» muestra solo lo que reconoce con prueba (un `target` exige `Cargo.toml` al lado y `CACHEDIR.TAG` dentro; el nombre solo no basta) y de quién es: se puede regenerar, son tus archivos, es de Windows o solo se muestra. Lo que no está en ninguna categoría no se ha reconocido: no significa que se pueda quitar. Lo que se puede liberar puede ser menos que lo mostrado, porque hay archivos compartidos entre carpetas.

Cada análisis completo se guarda en `%LOCALAPPDATA%\Purifex\disk\` (se conservan los 20 últimos). Guarda nombres y tamaños de carpetas, no el contenido de ningún archivo.

## Preguntarle a tu IA (MCP)

Tu IA puede leer el último análisis guardado y decirte qué podrías quitar. Es de **solo lectura**: no puede borrar, ni analizar el disco.

> **Privacidad:** las rutas que la IA consulte, que pueden incluir tu nombre de usuario y nombres de proyectos, llegan al proveedor del modelo que uses.

1. Instala la copia (`tools/install.ps1`) y haz un análisis (botón «Analizar disco»).
2. Añade el servidor a tu cliente. Con Claude Code, usa la orden que el script escribe al acabar, con la ruta de la copia instalada:

   ```
   claude mcp add --scope user purifex -- "C:\Users\<tú>\AppData\Local\Programs\Purifex\purifex.exe" mcp
   ```

   Para otro cliente: el comando es `purifex.exe` y su único argumento, `mcp` (entrada y salida estándar).
3. Pregunta: «Usa Purifex: ¿por qué está lleno mi disco y qué podría quitar?».

Antes de quitar algo, comprueba la respuesta en la página Disco y cierra los programas que lo usen. Mientras tu cliente tenga el servidor abierto, Windows no deja reemplazar ese `purifex.exe`: ciérralo antes de actualizar la copia. Compilar no se ve afectado, porque la copia no es la de `target`.

## Más

- `ARCHITECTURE.md`: las capas y las reglas.
- `CONTRIBUTING.md`: qué debe pasar antes de un cambio y las reglas de diseño (KISS, DRY, SOLID).
- `docs/FASE1_PLAN.md`: el plan de la fase actual.
- `docs/DISK_CLEANER_PLAN.md`: el plan de la parte de disco.
- `docs/DESIGN.md`: el diseño de la interfaz (referencia en `design/screen.png`, iconos Lucide).

## La interfaz

`purifex ui` abre una ventana **nativa** (Win32 + Direct2D, iconos Lucide): un solo proceso, ~48 MB y 0 % de CPU cuando no la tocas. No usa navegador ni servidor local. Con `--screenshot` guarda la misma pantalla como PNG, que es como se comprueba el diseño.
