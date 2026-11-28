# 0004 — Separar la dirección de escucha del daemon de la del CLI

## Objetivo
Que la dirección en la que escucha el daemon, la dirección a la que conecta el CLI y la dirección que se muestra a quien quiere jugar sean tres datos distintos de la config. Así cada entorno puede tener el valor correcto para cada cosa (p. ej. en Docker el daemon escucha en `0.0.0.0` y el CLI conecta a `127.0.0.1`), y `mc start` dice la dirección que hay que poner en Minecraft.

## Contexto
Hoy el mismo `[client]` (`ClientCfg`, `crates/mc_config/src/lib.rs`) se usa para tres cosas:
- `crates/mc_daemon/src/main.rs:21`: el daemon hace `bind` en `cfg.client.get_addr()`.
- `crates/mc_cli/src/main.rs`: el CLI conecta a esa misma dirección (o a `--address`).
- `crates/mc_daemon/src/actor.rs:55`: la respuesta de `Start` (`StartData.address`, en `crates/mc_types/src/tcp/schemas.rs`) devuelve esa dirección, y `crates/mc_cli/src/commands/start.rs` la muestra como `Address:`. Es la dirección del daemon (puerto 7110), no la del servidor Minecraft. En `prod` sería `0.0.0.0:7110`, que no sirve para nada.

En `prod` (Docker) el daemon tiene que escuchar en `0.0.0.0` para que funcione el `7110:7110` de `docker-compose.yml`, y por eso `config/prod.toml` tiene `[client] host = "0.0.0.0"`, que es incorrecto como dirección de conexión. Además, `get_addr` hace `format!("{host}:{port}")`, así que un host IPv6 (`::1`) produce una dirección inválida.

## Decisiones (ya tomadas por el humano; tratarlas como requisitos)
- **D1 — Dirección mostrada en `mc start`:** la que hay que poner en Minecraft para conectarse al servidor.
  - Nuevo campo opcional `[server] public_address` (texto libre, p. ej. `"mc.example.com"` o `"192.168.1.50:25565"`). Si está, se muestra tal cual.
  - Si no está, el CLI muestra `<host con el que ha conectado al daemon>:<puerto de Minecraft>`. El puerto de Minecraft es `server.healthcheck_port` (25565 por defecto), que el daemon envía en la respuesta de `Start`. Una IPv6 se muestra entre corchetes.
- **D2 — Compatibilidad:** si falta `[daemon] bind`, se usa el valor por defecto `127.0.0.1:7110`. No se mantiene el comportamiento antiguo de escuchar en lo que diga `[client]`.

## Alcance
Incluye:
- `mc_config`: campo `bind` en `DaemonCfg` y `public_address` en `ServerCfg`. Corregir los doc-comments de `ClientCfg`, que hoy hablan de "bind".
- `mc_daemon`: escuchar en `cfg.daemon.bind` y rellenar la respuesta de `Start` según D1.
- `mc_types`: cambiar `StartData` para llevar lo que necesita D1. Se permite cambiar este struct; CLI y daemon se publican juntos.
- `mc_cli`: mostrar la dirección según D1 en `commands/start.rs`.
- `config/dev.toml` y `config/prod.toml`.
- CLAUDE.md: corregir la frase que dice que `[client]` configura el bind del daemon y la conexión del CLI a la vez. TASK.md autoriza esta edición.

No incluye:
- Validar `--address` (tarea 0002) ni cambiar cómo se imprimen los errores (tarea 0003).
- Leer `server.properties` para saber el puerto real de Minecraft.
- Averiguar la IP pública automáticamente (servicios externos, UPnP...).
- Validar el contenido de `public_address`.
- Cambiar `docker-compose.yml` ni el `Dockerfile`.
- Tocar `config/local.toml`: es del humano y está fuera del repo.

## Criterios de aceptación
- [ ] CA1: `DaemonCfg` tiene `bind: std::net::SocketAddr`. Una config sin `[daemon] bind` carga bien y da `127.0.0.1:7110`.
- [ ] CA2: un `bind` inválido (`"0.0.0.0"` sin puerto, `"abc:7110"`, `"::1:7110"`) hace fallar la carga de la config con un error que permite saber que el problema es `bind`. `"[::1]:7110"` y `"0.0.0.0:7110"` son válidos.
- [ ] CA3: el daemon escucha en `daemon.bind`, aunque `[client]` tenga otra dirección. `[client]` ya no influye en el `bind`.
- [ ] CA4: `config/prod.toml` tiene `[daemon] bind = "0.0.0.0:7110"` y `[client] host = "127.0.0.1"`. `config/dev.toml` tiene `[daemon] bind = "127.0.0.1:7110"`. Ambos ficheros se cargan sin error (test que los parsea).
- [ ] CA5: `ServerCfg` tiene `public_address: Option<String>`, que por defecto es `None`. Con `public_address = "mc.example.com"`, `mc start` muestra exactamente `mc.example.com`.
- [ ] CA6: sin `public_address`, `mc start` muestra `<host con el que conectó>:<healthcheck_port>`. Con `127.0.0.1:7110` y puerto 25565 → `127.0.0.1:25565`; con `localhost:7110` → `localhost:25565`; con `[::1]:7110` → `[::1]:25565`. Se prueba con una función pura del CLI, sin daemon ni red.
- [ ] CA7: la etiqueta de `mc start` deja claro que es la dirección para conectarse desde Minecraft (no solo `Address:`).
- [ ] CA8: ningún código de producción de `mc_daemon` usa ya `cfg.client`.
- [ ] CA9: CLAUDE.md y los doc-comments de `ClientCfg`, `DaemonCfg` y `ServerCfg` describen el reparto nuevo: `[daemon] bind` para escuchar, `[client]` para conectar y `[server] public_address` para mostrar.

## Restricciones
- Sin dependencias nuevas.
- Variables de entorno: `APP__DAEMON__BIND` y `APP__SERVER__PUBLIC_ADDRESS` tienen que funcionar con el loader de config que ya existe, sin código especial.
- `kill_on_drop`, el patrón del actor y el resto del protocolo TCP no cambian.

## Código relevante
- `crates/mc_config/src/lib.rs`: `ClientCfg`, `DaemonCfg`, `ServerCfg`, `McConfig::new`
- `crates/mc_daemon/src/main.rs`: `bind` del listener
- `crates/mc_daemon/src/actor.rs`: construcción de la respuesta de `Start` (línea 55)
- `crates/mc_types/src/tcp/schemas.rs`: `StartData`
- `crates/mc_cli/src/commands/start.rs`: cómo se pinta la respuesta
- `config/dev.toml`, `config/prod.toml`, `docker-compose.yml` (solo para entender el contexto)

## Definición de terminado
- Todos los CA tienen test y pasan
- Suite completa, lint y formato en verde
- REVIEW.md con veredicto APROBADO
- El humano ha comprobado a mano que `docker compose up --build` arranca y que `mc status` conecta desde fuera del contenedor
