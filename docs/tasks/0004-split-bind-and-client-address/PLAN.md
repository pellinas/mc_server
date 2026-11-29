# PLAN — 0004 Separar la dirección de escucha del daemon de la del CLI

## Enfoque (3-5 líneas)
Se crean dos campos de config nuevos:
- `DaemonCfg.bind: SocketAddr`, con valor por defecto `127.0.0.1:7110`. Lo parsea serde, así que un valor inválido hace fallar la carga con un error que nombra la clave `daemon.bind`.
- `ServerCfg.public_address: Option<String>`.

El daemon escucha en `cfg.daemon.bind` y deja de leer `cfg.client`. La respuesta de `Start` pasa a llevar `StartData { version, public_address, minecraft_port }`, donde `public_address` sale de la config **del daemon** y `minecraft_port` es `server.healthcheck_port`. La dirección que se muestra al jugador la calcula una función pura del CLI, `minecraft_address(public_address, daemon_addr, port)`: devuelve `public_address` tal cual, aunque esté vacía, o `<host con el que conectó>:<port>`, con las IPv6 entre corchetes. Para poder probar la config sin ficheros ni variables de entorno reales, `McConfig::new` se parte en piezas compartidas (`defaults_builder`, `env_source`), y los tests usan una composición `#[cfg(test)]` que añade un TOML en memoria y un entorno simulado (`Environment::source`).

## Ficheros afectados (ruta — cambio)
- `crates/mc_config/src/lib.rs`
  - `DaemonCfg`: nuevo campo `#[serde(default = "default_bind")] pub bind: std::net::SocketAddr`. `fn default_bind() -> SocketAddr { SocketAddr::from(([127, 0, 0, 1], 7110)) }`, sin `unwrap` ni `parse`. Se añade al `Default`.
  - `ServerCfg`: nuevo campo `#[serde(default)] pub public_address: Option<String>`, con `None` en el `Default`.
  - Doc-comments (CA9):
    - `ClientCfg` y sus campos: es la dirección a la que **conecta** el CLI. No afecta a dónde escucha el daemon (ver `DaemonCfg::bind`). Se quita la palabra "bind".
    - `DaemonCfg::bind`: dirección en la que **escucha** el daemon (p. ej. `0.0.0.0:7110` en Docker). El formato es `ip:port`, o `[ipv6]:port` para IPv6, y no admite hostnames.
    - `ServerCfg::public_address`: texto libre que `mc start` muestra tal cual, sin validar, para conectarse desde Minecraft. La lee el daemon y la envía en la respuesta de `Start`. Si falta, el CLI usa `<host del daemon>:<healthcheck_port>`.
    - El doc del campo `McConfig::client`.
  - `McConfig::new` se refactoriza sin cambiar el comportamiento:
    - `fn defaults_builder() -> Result<ConfigBuilder<DefaultState>>`: capa 1, los defaults.
    - `fn env_source() -> Environment`: devuelve `Environment::with_prefix("APP").separator("__")`.
    - `new()` usa las dos piezas, y las capas 2 a 4 quedan igual.
  - `#[cfg(test)] fn from_layers(toml: &str, env: config::Map<String, String>) -> Result<McConfig>`: defaults, luego `File::from_str(toml, FileFormat::Toml)` y luego `env_source().source(Some(env))`. Va en `#[cfg(test)]` para que no salga `dead_code` en la build normal.
  - Bloque `#[cfg(test)] mod tests` con los tests de CA1, CA2, CA4 y CA5 (config). Ver el Plan de tests.
- `crates/mc_types/src/tcp/schemas.rs`: `StartData` pasa a ser:
  ```rust
  pub struct StartData {
      pub version: String,
      /// `[server] public_address` del daemon, si está configurada. Se muestra tal cual.
      #[serde(default)]
      pub public_address: Option<String>,
      /// Puerto de Minecraft (`server.healthcheck_port` del daemon).
      pub minecraft_port: u16,
  }
  ```
  Se elimina `address`. Es el único cambio de protocolo, y TASK.md lo autoriza.
- `crates/mc_daemon/src/actor.rs`
  - `DaemonCommand::Start(oneshot::Sender<Result<StartData, String>>)`. Hoy es `(String, String)`.
  - Nueva `pub(crate) fn start_data(cfg: &McConfig, version: String) -> StartData`. Usa solo `cfg.server.public_address` y `cfg.server.healthcheck_port` (decisión 3).
  - En `start()`, se quita `cfg.client.get_addr()`. Antes del `tokio::spawn` se clonan `public_address` y `healthcheck_port`, o la propia `ServerCfg`, y al llegar a `Running` se responde `Ok(StartData { .. })`. El patrón oneshot y las ramas de timeout y force-kill no cambian.
  - Unit test de `start_data`.
- `crates/mc_daemon/src/tcp.rs`
  - `server_loop(addr: SocketAddr, tx)`. Hoy recibe `&str`.
  - `TcpListener::bind(addr)` con `anyhow::Context`: `"no se pudo escuchar en {addr} ([daemon] bind)"`.
  - El log pasa a `info!("daemon TCP listening on {}", listener.local_addr()?)`, con la dirección real.
  - `process_request`: `Ok(data) => ResponsePayload::Start(data)`.
  - Se quita el `use StartData` si deja de usarse.
- `crates/mc_daemon/src/main.rs`: `let addr = cfg.daemon.bind;` (es `Copy`) y `tcp::server_loop(addr, tx)`. Ya no aparece `cfg.client`.
- `crates/mc_daemon/tests/bind_addr.rs` (nuevo): test de integración de CA3 contra el binario `mc_daemon`. Lleva un helper de aislamiento local, copia mínima de `isolate` de `mc_cli/tests/common`, porque no se puede compartir entre crates sin crear uno nuevo.
- `crates/mc_daemon/tests/no_client_cfg.rs` (nuevo): test de CA8 que inspecciona el código fuente. Sigue el precedente de `mc_cli/tests/error_output.rs::client_source_has_no_panics`.
- `crates/mc_cli/src/commands/start.rs`
  - `pub fn minecraft_address(public_address: Option<&str>, daemon_addr: &str, minecraft_port: u16) -> String`, una función pura.
  - `pub const MINECRAFT_ADDRESS_LABEL: &str = "Connect from Minecraft";`. Es la etiqueta de CA7, con el texto confirmado por el humano (decisión 4). La línea queda `Connect from Minecraft: <dirección>`.
  - En `run(address)`: `let shown = minecraft_address(start.public_address.as_deref(), address, start.minecraft_port);` y se imprime con la nueva etiqueta. El pie `"You can connect now."` pasa a `"Add it in Minecraft: Multiplayer > Add Server."`, también confirmado (decisión 4).
  - Unit tests de CA5, CA6 y CA7.
- `crates/mc_cli/src/commands/mod.rs`: el test `payload_kind_names_every_variant` construye `StartData` con los campos nuevos. Además se añade un test de ida y vuelta por JSON de `ResponsePayload::Start`, tanto con `Some` como con `None` en `public_address`, que comprueba que sigue deserializando como `Start` dentro del `untagged`.
- `config/dev.toml`: añadir `bind = "127.0.0.1:7110"` en `[daemon]`.
- `config/prod.toml`: `[client] host = "127.0.0.1"` (hoy vale `"0.0.0.0"`) y añadir `bind = "0.0.0.0:7110"` en `[daemon]`. Se puede dejar `public_address` como comentario de ejemplo (`# public_address = "mc.example.com"`), sin activarla.
- `CLAUDE.md` (lo autoriza TASK.md):
  - En Configuration, la frase "The `[client]` section configures **both** the daemon's bind address and the CLI's connect address — they share one socket pair." se sustituye por el reparto nuevo:
    - `[daemon] bind` para escuchar: es un `SocketAddr`, por defecto `127.0.0.1:7110` y `0.0.0.0:7110` en prod/Docker.
    - `[client] host/port` para que conecte el CLI.
    - `[server] public_address` (opcional) para lo que muestra `mc start`. Viene de la config del daemon y, si falta, se usa `<host del daemon>:<healthcheck_port>`.
    - Se mencionan `APP__DAEMON__BIND` y `APP__SERVER__PUBLIC_ADDRESS`.
  - En la descripción de `mc_daemon` (Architecture), se cambia la mención a la respuesta de Start si hace falta. No se toca nada más.
- No se tocan:
  - `docker-compose.yml`, el `Dockerfile` ni `config/local.toml`.
  - `ClientCfg::get_addr` (decisión 1: queda fuera de alcance).
  - `address.rs`, `mc_process` ni el resto del protocolo.
- **No se añade ninguna dependencia:**
  - `SocketAddr` es de std.
  - `config::{File, FileFormat, Environment::source, Map}` ya vienen en `config 0.15`, con el feature `toml` que se usa hoy.
  - Los tests de `mc_daemon` usan solo std, `serde_json` y `mc_types`, que ya son dependencias normales del crate. No se usa `tempfile` en `mc_daemon`.

## Pasos (numerados; cada uno con su verificación)

1. **`mc_config`: campos nuevos, refactor del loader y doc-comments.**
   - Añadir `bind` y `public_address` con sus defaults y docs.
   - Extraer `defaults_builder()` y `env_source()`, y hacer que `new()` las use.
   - Añadir `#[cfg(test)] from_layers` y los unit tests de CA1, CA2, CA4 y CA5 (config).
   - Actualizar los docs de `ClientCfg` y `McConfig::client`.
   - En este paso `mc_daemon` sigue compilando sin cambios, porque sigue usando `cfg.client`.
   - Verificación:
     - `cargo build --workspace`, `cargo test -p mc_config` y `cargo clippy -p mc_config --all-targets -- -D warnings`.
     - A mano: `$env:APP__DAEMON__BIND="abc:7110"; cargo run -p mc_cli -- status` muestra una línea `caused by:` con `daemon.bind`. Después, `Remove-Item Env:APP__DAEMON__BIND`.

2. **`config/dev.toml` y `config/prod.toml`.**
   - Hacer los cambios de CA4. El test que parsea los dos ficheros, del paso 1, pasa a comprobar también los valores nuevos.
   - Verificación: `cargo test -p mc_config`. El test hace `include_str!` de ambos ficheros y comprueba `prod.daemon.bind == 0.0.0.0:7110`, `prod.client.host == "127.0.0.1"` y `dev.daemon.bind == 127.0.0.1:7110`.

3. **`mc_types::StartData` + daemon (`actor.rs`, `tcp.rs`, `main.rs`).**
   - Van en el mismo paso porque cambiar `StartData` rompe `tcp.rs`.
   - Cambios:
     - Nuevo tipo de respuesta de `DaemonCommand::Start`.
     - `start_data()`.
     - `server_loop(SocketAddr, …)`, con `Context` y log de `local_addr()`.
     - `main` usando `cfg.daemon.bind`.
   - En este paso `mc_cli` deja de compilar porque usa `start.address`. Lo más sencillo es hacer los pasos 3 y 4 en el mismo commit. Si se quiere que cada paso compile por separado, se puede hacer un parche temporal mínimo en `start.rs` (p. ej. imprimir `start.minecraft_port`) y completarlo en el paso 4.
   - Unit test `actor::tests::start_data_*`.
   - Verificación: `cargo build -p mc_daemon`, `cargo test -p mc_daemon --lib` y `rg "\.client" crates/mc_daemon/src`, que no debe devolver nada.

4. **CLI: `minecraft_address`, etiqueta y render en `start.rs`; tests en `commands/mod.rs`.**
   - Algoritmo de `minecraft_address`:
     1. Si `public_address` es `Some(p)`, devuelve `p.to_string()` sin tocarla: sin `trim`, sin validar y sin fallback. Una cadena vacía devuelve `""` (decisión 2).
     2. Si no, se saca el host de `daemon_addr`:
        - Si empieza por `[` y contiene `]`, el host es `daemon_addr[..=pos(']')]`, con los corchetes incluidos.
        - Si no y tiene `:`, el host es la parte izquierda de `rsplit_once(':')`. Si ese host contiene `:` (una IPv6 sin corchetes, que puede llegar de `[client] host = "::1"` vía `get_addr`), se envuelve en `[...]`.
        - Si no tiene `:`, el host es la cadena entera (caso defensivo).
     3. Devuelve `format!("{host}:{minecraft_port}")`.
   - Sin `unwrap` ni `expect`. Se usa `split_once` / `find`.
   - Verificación: `cargo build --workspace`, `cargo test -p mc_cli` y `cargo clippy --workspace --all-targets -- -D warnings`.

5. **Tests de integración del daemon (CA3 y CA8).**
   - Crear `crates/mc_daemon/tests/bind_addr.rs` y `crates/mc_daemon/tests/no_client_cfg.rs`, según el Plan de tests.
   - Verificación: `cargo test -p mc_daemon --test bind_addr` y `cargo test -p mc_daemon --test no_client_cfg`.

6. **CLAUDE.md.**
   - Sustituir la frase de Configuration y ajustar la mención de Start, según "Ficheros afectados".
   - Verificación: `rg "configures \*\*both\*\*" CLAUDE.md` no devuelve nada, y `rg "daemon\] bind|public_address" CLAUDE.md` devuelve las líneas nuevas.

7. **Verificación final.**
   - `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`.
   - A mano (DoD, lo hace el humano):
     - `docker compose up --build`.
     - Desde el host, `cargo run -p mc_cli -- status` con `RUN_MODE` sin definir (o sea, dev): `127.0.0.1:7110` debe llegar al puerto publicado.
     - Opcionalmente, `mc start` debe mostrar `Connect from Minecraft: 127.0.0.1:25565`.

## Plan de tests (criterio de aceptación → test)
Notas comunes:
- Los tests de config son unit tests en `crates/mc_config/src/lib.rs`. Usan `from_layers(toml, env)`, que no lee `config/`, `config/local.toml` ni el entorno real, así que no dependen del cwd ni de `APP__*`. Tampoco usan `std::env::set_var`, que en edition 2024 es `unsafe`.
- Helper de test `fn chain(e: &dyn std::error::Error) -> String`: concatena `e` y todos sus `source()`.

- **CA1** → `mc_config::tests::bind_defaults_when_missing`:
  - `McConfig::default().daemon.bind == SocketAddr::from(([127,0,0,1],7110))`.
  - `from_layers("", {})` y `from_layers("[daemon]\norphan_policy = \"kill\"\n", {})` cargan bien y dan `127.0.0.1:7110`. Esto comprueba también que el `SocketAddr` del default sobrevive a la serialización por `Config::try_from`.
- **CA2** → `mc_config::tests::invalid_bind_fails_naming_the_key` y `valid_bind_forms`:
  - Para `"0.0.0.0"`, `"abc:7110"` y `"::1:7110"`: `from_layers(&format!("[daemon]\nbind = \"{v}\"\n"), {})` es `Err`, y `chain(&err)` contiene `daemon.bind`. config 0.15 añade la clave con `prepend_key`: `… for key \`daemon.bind\``.
  - El mismo caso por entorno: `from_layers("", {"APP__DAEMON__BIND": "abc:7110"})` es `Err` y su cadena contiene `daemon.bind`.
  - `"[::1]:7110"` y `"0.0.0.0:7110"` cargan bien y dan el `SocketAddr` esperado.
  - `from_layers("", {"APP__DAEMON__BIND": "0.0.0.0:7110"})` da `0.0.0.0:7110`. Esto cubre la restricción de que `APP__DAEMON__BIND` funcione sin código especial.
- **CA3** → `mc_daemon/tests/bind_addr.rs::daemon_listens_on_daemon_bind_not_client`:
  - Preparación:
    - `busy = std::net::TcpListener::bind("127.0.0.1:0")`. Su puerto B se usa como `[client]` y el test lo mantiene ocupado hasta el final.
    - Puerto libre A: `bind("127.0.0.1:0")`, leer el puerto y `drop`.
    - Directorio temporal: `std::env::temp_dir().join(format!("mc_daemon_bind_{}_{A}", std::process::id()))`, con `create_dir_all`, y `remove_dir_all` (best effort) al final.
  - Lanzamiento:
    - `Command::new(env!("CARGO_BIN_EXE_mc_daemon"))` con cwd en ese directorio, que no tiene `config/` ni pidfile.
    - Se quitan `RUN_MODE` y `APP__*` sin distinguir mayúsculas, igual que hace `isolate`, y sin `env_clear()`, porque Windows necesita `SystemRoot`.
    - Variables: `APP__DAEMON__BIND=127.0.0.1:A`, `APP__CLIENT__HOST=127.0.0.1`, `APP__CLIENT__PORT=B`, `NO_COLOR=1` y `RUST_LOG=info`. En Unix, además, `XDG_CONFIG_HOME` y `HOME` apuntando al directorio temporal.
    - `stdout` y `stderr` en `piped`.
    - Un guard con `Drop` hace `kill()` + `wait()` aunque el test falle.
  - Espera, sin `sleep`:
    - Un hilo lee `stdout` por líneas y las envía por `std::sync::mpsc`.
    - El test hace `recv_timeout` hasta que llega una línea con `daemon TCP listening on`, con un plazo total de unos 20 s.
    - Si el canal se cierra antes, el daemon ha muerto: el test falla y muestra el `stderr`.
  - Comprobaciones:
    - Esa línea contiene `127.0.0.1:A`.
    - `TcpStream::connect(127.0.0.1:A)`, con `set_read_timeout(5s)`. Se escribe `serde_json::to_string(&TcpRequest::Status)` + `\n`, se lee una línea y se deserializa como `TcpResponse`. Debe dar `success == true` y `data` igual a `ResponsePayload::Status(ServerState::Stopped)`.
    - El daemon no ha intentado escuchar en B. Si lo hubiera hecho, el `bind` habría fallado porque B está ocupado y el proceso habría terminado antes del log.
- **CA4** → `mc_config::tests::checked_in_config_files_load`:
  - `from_layers(include_str!("../../../config/prod.toml"), {})` da `daemon.bind == 0.0.0.0:7110` y `client.host == "127.0.0.1"`.
  - Lo mismo con `dev.toml` da `daemon.bind == 127.0.0.1:7110`.
  - Los dos se cargan sin error.
- **CA5**:
  - `mc_config::tests::public_address_default_and_override`:
    - `ServerCfg::default().public_address.is_none()` y `from_layers("", {})` da `None`.
    - `from_layers("[server]\npublic_address = \"mc.example.com\"\n", {})` da `Some("mc.example.com")`.
    - `from_layers("", {"APP__SERVER__PUBLIC_ADDRESS": "mc.example.com"})` da lo mismo. Esto cubre la restricción de las variables de entorno.
  - `mc_daemon::actor::tests::start_data_uses_server_cfg` (decisión 3):
    - Con `server.public_address = Some("mc.example.com")`, `server.healthcheck_port = 25570` y `client.host = "10.9.9.9"`, `start_data(&cfg, "1.21".into())` da `public_address == Some("mc.example.com")`, `minecraft_port == 25570` y `version == "1.21"`.
    - Con `public_address = None` da `None`.
  - `mc_cli::commands::start::tests::public_address_shown_verbatim`:
    - `minecraft_address(Some("mc.example.com"), "127.0.0.1:7110", 25565) == "mc.example.com"`.
    - Con `Some("192.168.1.50:25565")` devuelve esa misma cadena, sin cambios.
    - Decisión 2: `minecraft_address(Some(""), "127.0.0.1:7110", 25565) == ""`. Una `public_address` vacía puesta de forma explícita sale vacía, sin fallback a `127.0.0.1:25565`.
- **CA6** → `mc_cli::commands::start::tests::fallback_uses_daemon_host_and_minecraft_port` (función pura, sin red):
  - `(None, "127.0.0.1:7110", 25565)` da `"127.0.0.1:25565"`.
  - `(None, "localhost:7110", 25565)` da `"localhost:25565"`.
  - `(None, "[::1]:7110", 25565)` da `"[::1]:25565"`.
  - Extra: `(None, "::1:7110", 25565)` da `"[::1]:25565"` (IPv6 sin corchetes salida de `get_addr`), y `(None, "mc_daemon:7110", 25570)` da `"mc_daemon:25570"`.
- **CA7** → `mc_cli::commands::start::tests::label_mentions_minecraft`:
  - `MINECRAFT_ADDRESS_LABEL == "Connect from Minecraft"` (decisión 4). Por tanto contiene `Minecraft` y es distinto de `"Address"`.
  - `run` imprime la dirección con esa constante y el pie `Add it in Minecraft: Multiplayer > Add Server.`. El reviewer lo comprueba leyendo el código.
  - Opcional (tester): test de integración en `mc_cli/tests/` contra un daemon falso.
    - El daemon responde a `start` con `TcpResponse::ok_with(ResponsePayload::Start(StartData { version: "1.21.10".into(), public_address: None, minecraft_port: 25565 }))`.
    - Se lanza `run(&["--address", &addr, "start"])`. stdout debe contener `Connect from Minecraft: 127.0.0.1:25565` y `Add it in Minecraft: Multiplayer > Add Server.`.
    - Segunda variante: con `public_address: Some("mc.example.com")`, debe mostrar `mc.example.com` y no `:25565`.
    - Para no duplicar código, se puede mover `fake_daemon` de `error_output.rs` a `tests/common/mod.rs`.
    - Con stdout capturado, `colored` no emite códigos ANSI.
- **CA8** → `mc_daemon/tests/no_client_cfg.rs::daemon_sources_do_not_use_client_cfg`: recorre de forma recursiva `concat!(env!("CARGO_MANIFEST_DIR"), "/src")` con `std::fs`, y comprueba que ningún `.rs` contiene `.client`. `handle_client` y `"client {} error"` no coinciden porque no van precedidos de punto. Se apoya en el grep del paso 3.
- **CA9**: lo revisa el reviewer en los doc-comments de `ClientCfg`, `DaemonCfg::bind`, `ServerCfg::public_address` y `McConfig::client`, y en el párrafo de CLAUDE.md. Ayudas mecánicas: los `rg` del paso 6 y `rg -i "bind" crates/mc_config/src/lib.rs`, que solo debe aparecer en `DaemonCfg`.
- Ida y vuelta del protocolo → `mc_cli::commands::tests::start_payload_roundtrip`: `serde_json::to_string(&TcpResponse::ok_with(ResponsePayload::Start(..)))` y `from_str::<TcpResponse>` dan `ResponsePayload::Start` con los mismos campos, tanto con `Some` como con `None` en `public_address`.
- Regresión: `config_failure_reports_cause_and_hint`, `address_flag.rs` y los tests de `mc_process` pasan sin cambios.

## Riesgos
- **Ruptura de protocolo:** un CLI antiguo contra un daemon nuevo, o al revés, no deserializa `Start`: le faltan `address` o `minecraft_port`, y el `untagged` acaba en error de JSON. TASK.md lo acepta porque CLI y daemon se publican juntos. `#[serde(default)]` en `public_address` evita como mínimo que un `null` o un campo ausente rompa la deserialización.
- **`untagged` de `ResponsePayload`:** `StartData` sigue teniendo campos obligatorios (`version`, `minecraft_port`) que no comparte con `Op`. Así un `OpResult` no puede deserializar como `Start`, ni al revés. Lo cubre el test de ida y vuelta.
- **Un `bind` inválido rompe también el CLI:** el CLI carga la misma `McConfig`, así que un `[daemon] bind` mal escrito hace fallar `mc status` con `failed to load config` y la causa `daemon.bind`. Es coherente con tener una config compartida, pero es un cambio de comportamiento.
- **Hostnames en `bind`:** `SocketAddr` no acepta `localhost:7110`. Lo exige CA1/CA2, y se documenta en el doc-comment.
- **Cambio de comportamiento con configs locales antiguas:** quien tenga `[client] host = "0.0.0.0"` en su `config/local.toml` u OS config para que el daemon escuche fuera del host pasará a escuchar solo en `127.0.0.1:7110` (D2). En Docker eso lo cubre `prod.toml`, montado como volumen. No tocamos `local.toml`, pero conviene avisar al humano.
- **`public_address` vacía:** por decisión del humano (2), `public_address = ""` o `APP__SERVER__PUBLIC_ADDRESS=` definida sin valor hacen que `mc start` muestre la etiqueta seguida de nada. Es el comportamiento esperado, no un bug, y lo fija el test de CA5.
- **`public_address` viene del daemon:** el CLI muestra la del daemon aunque su propia config tenga otra (decisión 3). En Docker manda el `prod.toml` del contenedor.
- **Test del binario del daemon (CA3):**
  - Hay una pequeña carrera entre liberar el puerto A y que el daemon lo ocupe. Si otro proceso lo toma, el daemon falla con un error claro (`Context` del paso 3) y el test falla de forma visible, sin colgarse.
  - En Windows no se puede aislar la capa de config del SO (`%APPDATA%\pllinas\mc_server\config`). Las variables `APP__*` del test tienen prioridad sobre ella, igual que en los tests del CLI.
  - El log se lee de stdout porque `tracing_subscriber::fmt` escribe ahí por defecto. Si alguien cambia el writer a stderr, el test debe leer ese flujo. Una opción es leer ambos, y el implementador puede hacerlo así desde el principio.
  - El `recovery::run` del arranque busca el pidfile en `runtime/server` relativo al directorio temporal, donde no hay nada, así que el arranque es limpio.
- **Log con `local_addr()`:** el mensaje sigue empezando por `daemon TCP listening on`, y nadie más depende de su texto.
- **Serialización del default `SocketAddr` por `Config::try_from`:** serde lo serializa como cadena en formatos legibles, y config lo es. Si no fuera así, CA1 fallaría en el paso 1 y se detectaría enseguida.

## Preguntas abiertas
Ninguna pendiente. El humano ha aprobado el plan y ha respondido a las cuatro preguntas. Decisiones:
1. **`ClientCfg::get_addr` con IPv6** → no se toca en esta tarea. Queda fuera de alcance y anotado como posible tarea futura: poner corchetes al host si contiene `:`, para que `[client] host = "::1"` dé `[::1]:7110`. Mientras tanto, `minecraft_address` tolera la forma sin corchetes.
2. **`public_address` vacía** → se muestra tal cual. Si se pone vacía de forma explícita, sale vacía; no hay fallback. Lo cubre el caso `minecraft_address(Some(""), "127.0.0.1:7110", 25565) == ""` en CA5.
3. **Origen de `public_address`** → confirmado: sale de la config del daemon y viaja en `StartData`, junto con `minecraft_port`.
4. **Textos de `mc start`** → confirmados: `Connect from Minecraft: <dirección>` (constante `MINECRAFT_ADDRESS_LABEL = "Connect from Minecraft"`) y el pie `Add it in Minecraft: Multiplayer > Add Server.`.
