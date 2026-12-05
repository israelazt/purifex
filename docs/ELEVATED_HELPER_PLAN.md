# Purifex · Ventana sin permisos y un auxiliar elevado (plan, 2026-12-04)

> Estado: **solo plan** (`DIAGNOSIS.md`, P2.7). Las decisiones marcadas (D) esperan confirmación.

## Objetivo

La ventana nunca se cierra para pedir permiso. Windows lo pide una vez por sesión, solo cuando
algo de todo el equipo va a cambiar, y lo de un solo usuario no lo pide.

## Decisiones

| # | Decisión | Motivo |
|---|---|---|
| D1 | El auxiliar es el mismo `purifexw.exe` con la orden `helper <tubería>` | Un solo programa que empaquetar |
| D2 | Hablan por una tubería con nombre, una línea JSON por mensaje | Ya hay `serde_json`; se lee en un registro |
| D3 | La tubería solo la abre el mismo usuario, y el auxiliar comprueba que quien llama es el `purifexw.exe` de su carpeta | Un auxiliar elevado que obedece a cualquiera es una puerta |
| D4 | El auxiliar no recibe órdenes de borrar rutas: recibe la app y las claves de los restos, y vuelve a aplicar las reglas del dominio antes de tocar nada | La misma garantía que hoy: solo se quita lo que las reglas proponen |
| D5 | Vive lo que viva la ventana y sale si la tubería se cierra | Un permiso por sesión, ninguno que quede |

## Fuera de este plan

Un servicio de Windows, tareas programadas con privilegios y cualquier forma de saltarse el aviso.

## Conceptos nuevos

| Tipo | Qué es |
|---|---|
| `Privileged` (puerto) | Lo que necesita permiso: punto de restauración, copia del registro, quitar un resto del sistema, quitar la entrada al forzar, lanzar un desinstalador de `HKLM` |
| `Request` / `Reply` (dominio) | Los mensajes, con su conversión a línea y sus tests |

## Bloques

1. **Mensajes y reglas.** `Request`/`Reply` en el dominio; qué acción necesita permiso, como
   función con tests. *Hecho cuando* cada mensaje va y vuelve y una orden desconocida se rechaza.
2. **El auxiliar sin permisos.** La tubería y `helper`, todavía sin elevar, tras el puerto.
   *Hecho cuando* una desinstalación completa pasa por él en un test.
3. **Elevarlo.** `runas` al primer pedido; negarlo deja la ventana como estaba. *Hecho cuando*
   desinstalar una app de `HKLM` y una de `HKCU` no reinicia la ventana, la de `HKCU` no pide
   permiso y en una sesión Windows pide permiso una sola vez (prueba de `E2E_LOG.md`).
4. **Quitar el reinicio.** Se borran `Resume` y `restart_elevated`; con ellos, `as_the_person`.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Otro programa del usuario habla con el auxiliar | D3 y D4; revisión de seguridad antes del bloque 3 |
| El auxiliar queda vivo | D5, y un tiempo sin pedidos también lo cierra |
| Los resultados lentos (copias, borrados) bloquean la tubería | Cada pedido lleva número; las respuestas se leen sin esperar |
