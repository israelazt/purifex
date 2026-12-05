# Primera versión para compartir (0.1.0)

> Estado: **0.1.0 publicada** el 2026-12-04, por decisión del autor antes de la revisión de lo que
> borra (R2) y de sus pruebas (R3), que siguen pendientes y salen en la 0.1.1.

## Decisiones

- Se instala y actualiza con Fexarium; no hay instalador propio.
- Entra: desinstalar y limpiar restos, basura de Windows, arranque, análisis de disco y la lista
  de drivers. Queda fuera el borrado de cachés y compilaciones (`DISK_CLEANER_PLAN.md`, bloque 3).
- Los datos nuevos van a `%LOCALAPPDATA%\Fexarium\Purifex`. Donde ya existe
  `%LOCALAPPDATA%\Purifex` y no la nueva, se sigue usando la anterior: la cuarentena guarda rutas
  completas.
- Dos programas: `purifex.exe` (consola, la orden) y `purifexw.exe` (la ventana del menú Inicio).

## R0 · Antes de cada etiqueta

Una línea en `E2E_LOG.md` para el commit que se va a etiquetar, con todo en «pasa». Sin ella no
hay etiqueta, aunque las pruebas automáticas y el paquete estén en verde: la 0.1.0 salió así y
ningún desinstalador arrancaba desde la ventana.

## R1 · Empaquetado — hecho

`fexarium.json`, `--version`, `purifexw.exe`, `LICENSE`, `THIRD_PARTY.md`, `tools/package.ps1`,
`tools/check_install.ps1`, el flujo `release.yml` y el README de quien instala. Probado en local:
el paquete (2,3 MB) pasa `check_install.ps1`.

`THIRD_PARTY.md` se actualiza al cambiar las dependencias.

## R2 · Revisión de lo que borra

1. Desinstalación forzada, restos, cuarentena, vaciado y caducidad de 7 días.
2. Los cambios que `BETTER_THAN_REVO_PLAN.md` marca como pendientes de revisión.
3. La ventana durante el análisis de disco (`DISK_CLEANER_PLAN.md`, 1.6).
4. La ventana cierra en menos de 10 s al pedírselo, también con trabajo en marcha (lo exige
   Fexarium).

## R3 · Pruebas del autor (como administrador)

1. `tools/sonda.ps1 ciclo` y `comparar`; desinstalar Fex Sonda desde la ventana: no se traba y
   nunca nombra a la Vecina.
2. Punto de restauración, borrado al reiniciar, una entrada de `HKLM` en Arranque y la limpieza
   del `Temp` real.
3. `purifexw.exe`: abre sin consola y «reiniciar como administrador» vuelve a la misma página.

## R4 · Publicar — hecho

1. Etiqueta `v0.1.0`; el flujo publicó el paquete.
2. Instalado con Fexarium en su entorno aislado (`FEXARIUM_SANDBOX`): `--version` responde y
   `doctor` no encuentra nada. Falta en un Windows limpio.
3. Entrada en `catalog.json` de Fexarium.
