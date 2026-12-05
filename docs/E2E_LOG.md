# Pruebas de punta a punta

Antes de cada etiqueta (`RELEASE_PLAN.md`, R0). Con la versión que se va a publicar, abierta como
la abre quien la instala (`purifexw.exe`, desde el menú Inicio), **sin compilar a la vez** y con la
ventana hecha para el usuario, no con la orden.

## Recorrido

1. Desinstalar Fex Sonda (pide permiso, reinicia sin consola y sigue solo) y quitar sus restos.
   Repetir forzando (`tools/sonda.ps1` la instala).
2. Desinstalar una app de Windows Installer (MSI).
3. Desinstalar una app instalada solo para el usuario (`HKCU`).
4. Marcar dos apps y desinstalarlas en lote.
5. Medir el recorrido con `tools/respond.ps1`, y la CPU con el indicador girando 60 s.

## Pasa si

- Las desinstalaciones terminan sin error y los controles de Fex Sonda siguen (`fex-sonda status`).
- El registro de eventos tiene **como mucho un punto de restauración de Purifex** (8194).
- La ventana no deja de responder más de 200 ms; la CPU con el indicador queda bajo el 8 % de un
  núcleo.
- En el paso 3 el desinstalador **no** corre como administrador.
- Cerrar la ventana con trabajo en marcha tarda menos de 10 s.

## Registro

| Fecha | Commit | Pasos 1–4 | Puntos 8194 | Pausa mayor | CPU girando | Quién |
|---|---|---|---|---|---|---|
| | | | | | | |
