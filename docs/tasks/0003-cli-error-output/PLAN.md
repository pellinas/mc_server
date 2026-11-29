# PLAN — 0003 Salida de errores del CLI legible, con pistas y código de salida coherente

## Enfoque (3-5 líneas)
`main` deja de devolver `Result<()>` y pasa a ser `async fn main() -> ExitCode`. Llama a una `async fn run(..) -> Result<()>` privada. Si `run` devuelve `Err`, pinta el informe en stderr con un módulo nuevo, `mc_cli::report`, y sale con `Error::exit_code()`: 2 para errores de uso y 1 para el resto. `report` tiene tres funciones:
- `should_color(is_terminal, NO_COLOR)`, pura: decide si colorear.
- `format_report(err, hint, color) -> String`, pura: recorre `source()`.
- Una tercera que escribe en stderr.

El color usa secuencias SGR explícitas y solo en las etiquetas. Los códigos de color salen de `colored::Color::to_fg_str()`; negrita, tenue y reset van literales. No se usa el `Display` de `colored`, que depende de una decisión global ligada a stdout.

Los mensajes de `error.rs` se reescriben según D4. Las variantes de conexión guardan `address` y su `#[source]`, y `Error::hint()` da las pistas de D6. Los `panic!` de `client.rs` pasan a variantes nuevas. Sin subcomando, el CLI muestra la ayuda en stderr y sale con 2.

**Ampliación pedida explícitamente por el humano**, en dos partes:
- (A1) Una respuesta del daemon con `success = false` pasa a ser `Err(ErrorDaemonResponse)`.
- (A2) Una respuesta con `success = true` pero con un payload que no corresponde al comando pasa a ser `Err(ErrorUnexpectedResponse)`.

En ambos casos se informa en stderr sin necesidad de `-v` y se sale con 1.

## Ficheros afectados (ruta — cambio)
- `crates/mc_cli/src/error.rs`:
  - Reescribir todos los `#[error]` (D4).
  - Cambiar los campos de las variantes de conexión.
  - Añadir cuatro variantes nuevas:
    - `ErrorReadingResponse`
    - `ErrorConnectionClosed`
    - `ErrorDaemonResponse` (ampliación A1)
    - `ErrorUnexpectedResponse` (ampliación A2)
  - Añadir `impl Error { pub fn exit_code(&self) -> u8; pub fn hint(&self) -> Option<String> }`. Ambas con `match` exhaustivo, sin `_`, para que una variante nueva obligue a decidir su código y su pista.
  - Constantes `pub const EXIT_USAGE: u8 = 2` y `pub const EXIT_FAILURE: u8 = 1`.
  - Unit tests.
  - `AddressReason` no se toca.
- `crates/mc_cli/src/client.rs`:
  - `connect` hace `map_err` a `ErrorIoConnectingToDaemon { address, source }`.
  - `send` hace `map_err` a `ErrorSendingMessage { address, source }`.
  - Los dos `panic!` pasan a `Err(ErrorReadingResponse{..})` y `Err(ErrorConnectionClosed{..})`.
  - **(A1)** Si `!response.success`, devuelve `Err(ErrorDaemonResponse { message })` en vez de `Ok(response)`. Es el único sitio donde se decide, y las cuatro órdenes lo heredan.
  - Se mantiene el `debug!("Attempting to establish TCP connection")`, porque los tests de la 0002 dependen de él.
- `crates/mc_cli/src/commands/mod.rs` (A2): nuevo `pub(crate) fn payload_kind(p: &ResponsePayload) -> &'static str`. Hace un `match` exhaustivo sobre las variantes de `mc_types` y devuelve un nombre corto para el mensaje:

  | variante | nombre |
  |---|---|
  | `Status` | `status` |
  | `Start` | `start` |
  | `OpResult` | `op` |
  | `Simple` | `message` |
  | `None` | `empty` |

  `mc_types` no se toca.
- `crates/mc_cli/src/commands/{start,stop,status,op}.rs`:
  - **(A1)** Quitar la rama `else { tracing::error!(…) }` del `if response.success`. Deja de poder ejecutarse, porque `send_request` ya devuelve `Err` en ese caso. Queda solo el `match response.data`.
  - **(A2)** La rama `other => …` (hoy `_ => tracing::error!("Server returned invalid response.")`) pasa a `return Err(Error::ErrorUnexpectedResponse { command: "<cmd>", got: payload_kind(&other) })`. `<cmd>` es `start`, `stop`, `status` u `op`.
  - Las ramas de éxito no cambian, así que la salida cuando todo va bien tampoco.
- `crates/mc_cli/src/utils.rs`: sin cambios. `run_task` ya cierra el spinner con el mensaje de fallo cuando el futuro devuelve `Err`. Con A1, el spinner refleja también el fallo del daemon. Con A2 no: el spinner termina en "éxito", porque el payload se valida después de `run_task`. Ver Riesgos.
- `crates/mc_cli/src/report.rs` (nuevo): `should_color`, `format_report`, `print_report` y sus unit tests.
- `crates/mc_cli/src/lib.rs`: añadir `pub mod report;`.
- `crates/mc_cli/src/main.rs`:
  - `main -> ExitCode` y `run(..) -> Result<()>`.
  - Comprobar el subcomando ausente antes de cargar la config.
  - Quitar el `use tracing::error`, que deja de usarse.
- `crates/mc_cli/src/cli.rs`: añadir `#[command(arg_required_else_help = true)]` en `Cli`. `command` sigue siendo `Option<Commands>`.
- `crates/mc_cli/Cargo.toml`: **quitar** `config = "0.14"`.
  - **Justificación:** es limpieza de una dependencia sin uso; no se añade ninguna. Comprobado:
    - en `crates/mc_cli` no hay ningún `use config`, ningún `config::` propio (solo `mc_config::…`) ni `extern crate config`;
    - la única aparición de `config::` es un comentario en `tests/address_flag.rs:13`.
  - En `Cargo.lock`, `mc_cli` es el único que depende de `config 0.14.1` (`mc_config` usa `0.15.19`). El lock se actualiza y se commitea con el cambio.
- `crates/mc_config/src/error.rs` (aprobado por el humano): `#[error("Error trying to build the config object: {0}")]` pasa a `#[error("failed to build config")]`, sin `{0}`. Se mantiene `#[from]` como `source()`.
- `crates/mc_cli/tests/common/mod.rs` (nuevo):
  - Recibe los helpers `isolate`, `isolated_cmd`, `run_with_env`, `run` y `text`, movidos desde `address_flag.rs`.
  - Lleva `#![allow(dead_code)]` con un comentario: cada binario de test usa un subconjunto distinto y, sin él, `-D warnings` falla.
- `crates/mc_cli/tests/address_flag.rs`: `mod common; use common::*;` y quitar los helpers duplicados. Los tests existentes no cambian.
- `crates/mc_cli/tests/error_output.rs` (nuevo; **trabajo del tester**, como en la 0002): tests de integración de CA1-CA9, CA-A1 y CA-A2 contra el binario.
- No se tocan `mc_types`, el protocolo TCP, el daemon, `utils.rs` ni CLAUDE.md. No se añade ninguna dependencia.

## Pasos (numerados; cada uno con su verificación)

1. **Mensajes y variantes en `error.rs` + `client.rs` sin `panic!`.** Van en el mismo paso porque quitar `#[from] std::io::Error` rompe el `?` de `connect`. Tabla completa, con las variantes de las ampliaciones que se añaden en los pasos 2 y 3:

   | variante | campos | `#[error]` | exit | hint |
   |---|---|---|---|---|
   | `ErrorPBTemplate` | `(#[from] TemplateError)` | `invalid progress bar template` | 1 | — |
   | `ErrorLoadingConfigFile` | `(#[from] mc_config::error::Error)` | `failed to load config` | 1 | config (D6) |
   | `ErrorIoConnectingToDaemon` | `{ address: String, #[source] source: std::io::Error }` | `could not connect to daemon at {address}` | 1 | conexión (D6), con `address` |
   | `ErrorConnectingTimeout` | — (hoy sin uso, se conserva) | `timed out connecting to daemon` | 1 | — |
   | `ErrorDeserializingJson` | `(#[from] serde_json::Error)` | `invalid JSON in daemon request or response` | 1 | — (CA9) |
   | `ErrorSendingMessage` | `{ address: String, #[source] source: LinesCodecError }` | `failed to send request to daemon at {address}` | 1 | — |
   | `ErrorReadingResponse` (nueva) | `{ address: String, #[source] source: LinesCodecError }` | `failed to read response from daemon at {address}` | 1 | — |
   | `ErrorConnectionClosed` (nueva) | `{ address: String }` | `daemon at {address} closed the connection without responding` | 1 | — |
   | `ErrorBuildingLogger` | `(#[from] SetGlobalDefaultError)` | `failed to initialize logger` | 1 | — |
   | `ErrorInvalidAddress` | `{ value, reason }` (sin cambios) | `invalid daemon address '{value}': {reason}` | 2 | dirección (D6) |
   | `ErrorDaemonResponse` (nueva, A1, paso 2) | `{ message: String }` | `{message}` | 1 | — |
   | `ErrorUnexpectedResponse` (nueva, A2, paso 3) | `{ command: &'static str, got: &'static str }` | `unexpected response from daemon to '{command}': got {got} payload` | 1 | — |

   - Ningún `#[error]` interpola su `#[source]`/`#[from]` (D2). `reason`, `message`, `command` y `got` son campos, no sources.
   - Pistas, con el texto literal de D6:
     - Dirección: `pass --address as host:port, e.g. 127.0.0.1:7110, or omit it to use the [client] config`.
     - Conexión: `format!("is mc_daemon running at {address}? Start it with 'cargo run -p mc_daemon' or 'docker compose up', or pass --address")`.
     - Config: `check RUN_MODE (default: dev), config/<RUN_MODE>.toml, config/local.toml and APP__* environment variables`. `<RUN_MODE>` va literal, como en D6.
   - `client.rs`:
     - `TcpStream::connect(&self.address).await.map_err(|source| Error::ErrorIoConnectingToDaemon { address: self.address.clone(), source })?`. Lo mismo para `framed.send`.
     - Rama `Err(e)` de `next()`: `return Err(ErrorReadingResponse{..})`. Rama `None`: `Err(ErrorConnectionClosed{..})`.
     - Los `error!`/`warn!` de tracing se quedan.
     - En el fichero no queda ningún `panic!`, `unwrap()` ni `expect()`.
   - Unit tests en `error.rs` (`#[cfg(test)]`):
     - `exit_code` es 2 solo para `ErrorInvalidAddress`. Se comprueba al menos con `ErrorIoConnectingToDaemon`, `ErrorConnectionClosed` y `ErrorDeserializingJson` (construido con `serde_json::from_str::<serde_json::Value>("x").unwrap_err()`).
     - La pista de conexión contiene `address`.
     - `ErrorDeserializingJson`, `ErrorConnectionClosed` y `ErrorReadingResponse` dan `hint() == None`.
     - El `to_string()` de una variante con source no contiene el `to_string()` de su source. Para el io: `io::Error::new(ErrorKind::ConnectionRefused, "refused-xyz")`.
     - El mensaje de `ErrorInvalidAddress` contiene `'foo'` y no empieza por mayúscula.
   - Verificación:
     - `cargo build -p mc_cli`.
     - `cargo test -p mc_cli`: siguen pasando los tests de `address.rs` y `address_flag.rs`.
     - `cargo clippy -p mc_cli --all-targets -- -D warnings`.
     - `rg "panic!|unwrap\(|expect\(" crates/mc_cli/src/client.rs` no devuelve nada.

2. **Ampliación A1: `success = false` → `Err`.**
   - Variante `ErrorDaemonResponse { message: String }` con `#[error("{message}")]`, de modo que la primera línea sea `error: <mensaje del daemon>`, como pidió el humano.
     - Exit 1, sin pista: los fallos del daemon son variados y no tienen una solución común (D6).
     - No tiene `source`, así que no hay líneas `caused by:`.
   - En `client.rs`, tras deserializar: `if !response.success { warn!(…); return Err(Error::ErrorDaemonResponse { message: daemon_message(response.error) }); }`.
     - `daemon_message` es un helper privado: devuelve el texto recortado (`trim`) o, si viene `None` o vacío, `daemon reported a failure without details`. Sin `unwrap`.
   - En `commands/{start,stop,status,op}.rs`, quitar las ramas `else { tracing::error!(…) }`. El `if response.success { match … }` se reduce al `match response.data`.
   - `exit_code`/`hint` añaden la variante a su `match` exhaustivo: 1 y `None`.
   - Unit tests (en `client.rs` o `error.rs`):
     - `ErrorDaemonResponse { message: "boom" }.to_string() == "boom"`, con `exit_code() == 1` y `hint().is_none()`.
     - `daemon_message(None)` y `daemon_message(Some("  "))` dan el texto por defecto; `daemon_message(Some("x"))` da `x`.
   - Verificación: `cargo build -p mc_cli`, `cargo test -p mc_cli` y clippy. `rg "response.error" crates/mc_cli/src/commands` no devuelve nada.

3. **Ampliación A2: `success = true` con payload que no corresponde al comando → `Err`.**
   - Variante `ErrorUnexpectedResponse { command: &'static str, got: &'static str }` con `#[error("unexpected response from daemon to '{command}': got {got} payload")]`. Ejemplo: `error: unexpected response from daemon to 'status': got op payload`.
     - Va en minúscula y sin "Error" (D4). `command` y `got` son campos, no sources.
     - Exit 1, sin pista. La causa probable es que el CLI y el daemon tengan versiones distintas del protocolo, pero no es seguro, así que no hay una solución clara que ofrecer (D6).
   - `commands/mod.rs`: `pub(crate) fn payload_kind(p: &ResponsePayload) -> &'static str`, con `match` exhaustivo sin `_`. Si `mc_types` añade una variante, deja de compilar y obliga a nombrarla.
   - En cada comando, la rama comodín del `match response.data` pasa a ser `other => return Err(Error::ErrorUnexpectedResponse { command: "status", got: payload_kind(&other) })`, con `"start"`, `"stop"` y `"op"` en los otros tres. Si el `match` es la última expresión, se puede escribir en forma de expresión en vez de `return`; lo decide el implementador. Se quita `tracing::error!("Server returned invalid response.")`.
   - `exit_code`/`hint` añaden la variante a su `match` exhaustivo: 1 y `None`.
   - Unit tests:
     - En `commands/mod.rs`: `payload_kind` devuelve el nombre esperado para cada una de las 5 variantes de `ResponsePayload`.
     - En `error.rs`: `ErrorUnexpectedResponse { command: "status", got: "op" }.to_string() == "unexpected response from daemon to 'status': got op payload"`, con `exit_code() == 1` y `hint().is_none()`.
   - Verificación: `cargo build -p mc_cli`, `cargo test -p mc_cli` y clippy. `rg "Server returned invalid response" crates/mc_cli` no devuelve nada.

4. **`mc_config/src/error.rs` + quitar `config 0.14` de `mc_cli`.**
   - El mensaje pasa a `failed to build config`, sin `{0}`. La cadena del caso CA3 queda así:
     ```text
     error: failed to load config
       caused by: failed to build config
       caused by: invalid type: … for key `client.port` …
       hint: …
     ```
   - El daemon imprime con el `Debug` de `anyhow`, que ya muestra `Caused by:`. Sigue mostrando la causa, ahora sin duplicarla.
   - Quitar `config = "0.14"` de `crates/mc_cli/Cargo.toml`, y su comentario `# Config` si queda vacío.
   - Verificación:
     - `cargo build --workspace` (actualiza `Cargo.lock`).
     - `rg '"config 0.14' Cargo.lock` no devuelve nada.
     - `cargo tree -p mc_cli -e normal --depth 1` no lista `config`.
     - `cargo test -p mc_config` y `cargo test -p mc_cli`. El test `run_with_env_applies_extra_after_isolation` sigue encontrando `client.port`/`abc`.

5. **`report.rs`.**
   - `pub fn should_color(stderr_is_terminal: bool, no_color: Option<&std::ffi::OsStr>) -> bool`: `stderr_is_terminal && no_color.is_none_or(|v| v.is_empty())`, o un `match` si `Option::is_none_or` no está en la toolchain.
   - `pub fn format_report(err: &(dyn std::error::Error + 'static), hint: Option<&str>, color: bool) -> String`:
     - Primera línea: `{error_label} {err}`.
     - Por cada `source()`, en orden: `  {caused_label} {s}`.
     - Si hay pista: `  {hint_label} {hint}`.
     - Cada línea termina en `\n`.
     - Con `color`, cada etiqueta va envuelta en `\x1b[{sgr}m…\x1b[0m`, con `sgr` = `1;31` (rojo y negrita), `2` (tenue) y `36` (cian). Los códigos de color salen de `colored::Color::Red.to_fg_str()` y `Cyan.to_fg_str()`; negrita, tenue y reset van literales.
     - El texto de los mensajes no se colorea nunca, y no se toca `colored::control`.
   - `pub fn print_report(err: &crate::error::Error)`:
     - `color = should_color(std::io::stderr().is_terminal(), std::env::var_os("NO_COLOR").as_deref())`.
     - Escribe `format_report(err, err.hint().as_deref(), color)` en `std::io::stderr().lock()` con `write_all` e ignora el resultado. No usa `eprint!`, que hace panic si stderr está cerrado.
   - Unit tests:
     - `should_color` en todas las combinaciones: terminal + sin definir → true; terminal + `""` → true; terminal + `"1"` → false; sin terminal (sin definir, `""` o `"1"`) → false.
     - Salida exacta sin color, con un error de dos niveles y pista (tipo de error de prueba con `thiserror` y `#[source]`).
     - Sin pista, ninguna línea contiene `hint:`.
     - Con color, cada línea empieza por la etiqueta envuelta exacta (`"\x1b[1;31merror:\x1b[0m "`, `"  \x1b[2mcaused by:\x1b[0m "`, `"  \x1b[36mhint:\x1b[0m "`), y el resto de la línea no contiene `\x1b`.
     - Con `color=false`, la salida no contiene `\x1b`.
   - Verificación: `cargo test -p mc_cli report::` y clippy.

6. **`main.rs` y `cli.rs`.**
   - `cli.rs`: añadir `#[command(arg_required_else_help = true)]`. Con `mc` a secas, clap muestra la ayuda en stderr y sale con 2.
   - `main.rs`:
     ```text
     #[tokio::main]
     async fn main() -> ExitCode {
         let cli = Cli::parse();               // --help/--version: stdout, 0; uso incorrecto: stderr, 2 (clap)
         let Some(command) = cli.command else { // `mc -v`, `mc -a x` sin subcomando
             let _ = write!(stderr, "{}", Cli::command().render_help());
             return ExitCode::from(EXIT_USAGE);
         };
         match run(cli.verbose, cli.address.as_deref(), command).await {
             Ok(()) => ExitCode::SUCCESS,
             Err(e) => { report::print_report(&e); ExitCode::from(e.exit_code()) }
         }
     }
     ```
     - `run` contiene la lógica actual: logger, `McConfig::new()?`, `resolve_address(...)?` y el `match` de comandos, ya sin rama `None`.
     - La comprobación del subcomando va **antes** de cargar la config.
   - Verificación: `cargo build -p mc_cli` y, a mano en PowerShell:
     - `cargo run -p mc_cli` → ayuda y `$LASTEXITCODE` 2.
     - `cargo run -p mc_cli -- --address foo status` → `error: …'foo'…` + `hint:`, código 2.
     - `--help` → código 0.
     - Después, `cargo test -p mc_cli`.

7. **Helpers comunes de tests.** Crear `tests/common/mod.rs` con los helpers movidos sin cambios y actualizar `address_flag.rs`.
   - Verificación: `cargo test -p mc_cli --test address_flag` pasa igual que antes, y clippy `--all-targets` no da `dead_code`.

8. **Tests de integración `tests/error_output.rs`** (tester): ver el Plan de tests.
   - Verificación: `cargo test -p mc_cli --test error_output`.

9. **Verificación final:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`. Después, la comprobación manual de colores del humano (DoD).

## Plan de tests (criterio de aceptación → test)
Todos los tests de integración usan `common::run` / `run_with_env`. Están aislados de `RUN_MODE`/`APP__*`, con cwd en un tempdir, y leen `stdout` y `stderr` por separado.

Los tests con daemon falso usan un helper local de `error_output.rs`, `fake_daemon(reply: Option<String>) -> (String /*addr*/, JoinHandle)`:
- Hace `std::net::TcpListener::bind("127.0.0.1:0")` y, en un hilo, acepta una conexión.
- Pone `set_read_timeout(5s)` y **lee la línea de la petición** con `BufReader::read_line`.
- Si `reply` es `Some(r)`, escribe `r` + `\n`. Después suelta el stream.

Se lee la petición antes de cerrar para que el cierre sea un FIN limpio y no un RST, que en Windows daría `ErrorReadingResponse`. El hilo no se `join`ea si el cliente no llegó a conectar, para no colgar el test.

Las respuestas válidas se generan con los tipos reales: `serde_json::to_string(&TcpResponse::…)`. `mc_types` y `serde_json` ya son dependencias normales de `mc_cli`.

- **CA1** → `error_output::invalid_address_reports_usage_error`:
  - `run(&["--address","foo","status"])`.
  - La primera línea de stderr empieza por `error: ` y contiene `'foo'`.
  - Hay una línea exactamente igual a `  hint: pass --address as host:port, e.g. 127.0.0.1:7110, or omit it to use the [client] config`.
  - stdout+stderr no contienen `ErrorInvalidAddress`, `{` ni `}`.
  - Código 2.
  - Unit: `error::tests`.
- **CA2** → `error_output::connection_failure_reports_address_cause_and_hint`:
  - Puerto cerrado con `bind(":0")` + `drop`.
  - La primera línea es `error: could not connect to daemon at 127.0.0.1:<p>`.
  - Hay al menos una línea `  caused by: `.
  - La línea `  hint: ` contiene `127.0.0.1:<p>` y `cargo run -p mc_daemon`.
  - Código 1.
- **CA3** → `error_output::config_failure_reports_cause_and_hint`:
  - `run_with_env(&["status"], &[("APP__CLIENT__PORT","abc")])`.
  - La primera línea es `error: failed to load config`.
  - Alguna línea `  caused by: ` contiene `client.port` o `abc`.
  - La línea `  hint: ` empieza por `check RUN_MODE (default: dev)`.
  - Código 1.
- **CA4** → `error_output::no_subcommand_shows_help_and_exits_2`:
  - `run(&[])`: código 2; stderr contiene `Usage:` y `Commands:`.
  - Además, `run_with_env(&["-v"], &[("APP__CLIENT__PORT","abc")])`: código 2, `Usage:` en stderr y sin `failed to load config`.
- **CA5**:
  - En CA2 y CA3, para cada línea `  caused by: <x>`, `<x>` aparece exactamente una vez en stdout+stderr.
  - Unit: ningún `to_string()` contiene el de su `source()`.
- **CA6** → `error_output::help_and_version_exit_0_on_stdout`:
  - `--help` y `--version` salen con código 0, stdout no está vacío y ninguna línea de stdout ni de stderr empieza por `error:`.
  - La salida de `--version` contiene `0.1`.
- **CA7**:
  - Grep del paso 1.
  - `error_output::daemon_closing_without_response_is_an_error`: `fake_daemon(None)` + `status`.
    - La primera línea de stderr empieza por `error: ` y contiene `closed the connection`.
    - stdout+stderr no contienen `panicked`.
    - Código 1.
- **CA8**:
  - En los tests de CA1, CA2, CA3, CA9, CA-A1 y CA-A2, stderr no contiene `\x1b[`.
  - `report::tests::should_color_*`.
  - `report::tests::colored_output_only_on_labels`.
- **CA9**:
  - `error_output::invalid_json_response_has_no_hint`: `fake_daemon(Some("not json"))`.
    - stderr empieza por `error: invalid JSON`.
    - Hay al menos un `caused by:` y ninguna línea con `hint:`.
    - Código 1.
  - Unit: `ErrorDeserializingJson(..).hint().is_none()`.
- **CA-A1 (ampliación del humano: `success = false` → error y código 1)** → `error_output::daemon_failure_response_is_reported_and_exits_1`:
  - `fake_daemon(Some(serde_json::to_string(&TcpResponse::error("server already running xyz"))))` + `run(&["--address", &addr, "status"])`, **sin `-v`**.
  - La primera línea de stderr es exactamente `error: server already running xyz`.
  - Ninguna línea contiene `hint:` ni `caused by:`.
  - No aparece `panicked`, y el mensaje aparece una sola vez.
  - Código 1.
  - Unit: los del paso 2.
- **CA-A2 (ampliación del humano: `success = true` con payload inesperado → error y código 1)** → `error_output::unexpected_payload_is_reported_and_exits_1`:
  - Responde a `status` con el payload de `op`: `fake_daemon(Some(serde_json::to_string(&TcpResponse::ok_with(ResponsePayload::OpResult(Op { player: "Steve".into(), op: true })))))`, **sin `-v`**.
  - Ese JSON (`{"success":true,"data":{"player":"Steve","op":true}}`) solo deserializa como `OpResult` dentro del `untagged`: `ServerState` no acepta un objeto y a `StartData` le faltan campos.
  - La primera línea de stderr es exactamente `error: unexpected response from daemon to 'status': got op payload`.
  - No hay líneas `hint:` ni `caused by:`, ni aparece `panicked`.
  - Código 1.
  - Opcional, mismo test o uno hermano: `stop` respondido con `ResponsePayload::Status(ServerState::Running)` (JSON `"Running"`, que deserializa como `Status`) → `error: unexpected response from daemon to 'stop': got status payload`, código 1.
  - Unit: los del paso 3 (`payload_kind` de las 5 variantes; `to_string`/`exit_code`/`hint` de la variante).
- Regresión: los tests de `address.rs` y `address_flag.rs` pasan sin tocar sus asserts.

## Riesgos
- **`colored` y el destino de la salida:** `ColoredString::fmt` consulta `colored::control::SHOULD_COLORIZE`. Es global y depende de `NO_COLOR`, `CLICOLOR`/`CLICOLOR_FORCE` e `io::stdout().is_terminal()` (colored-2.2.0/src/control.rs:102). Por eso se usan secuencias SGR explícitas (decisión aprobada). Si se actualiza a colored 3, hay que revisar `to_fg_str`.
- **Windows y ANSI en stderr:** el CLI no activa el modo VT, y `colored::control::set_virtual_terminal` solo actúa sobre `STD_OUTPUT_HANDLE`. Windows Terminal y el conhost moderno interpretan VT; una consola antigua mostraría las secuencias en crudo. Lo cubre la comprobación manual del humano (DoD). No se activa VT a mano para no añadir `unsafe` ni `windows-sys`.
- **Spinner de indicatif** (se deja como está, por decisión del humano): con stderr en terminal, la línea final del spinner precede al informe. Con A2 esa línea dice "éxito" (p. ej. `Status received`) y justo debajo sale `error: unexpected response…`, porque el payload se valida después de `run_task`. Con stderr capturado (tests), indicatif no dibuja nada.
- **A2 y el `#[serde(untagged)]` de `ResponsePayload`:** el payload se deduce por forma, no por etiqueta. Un `Simple(msg)` cuyo texto coincida con el nombre de una variante de `ServerState` (`"Stopped"`, `"Running"`, …) deserializa como `Status`. Hoy el daemon responde a `stop` con `"El servidor ya estaba detenido."` o `"Server Stopped"`, que no coinciden. Pero si algún día respondiera exactamente `"Stopped"`, `mc stop` daría `ErrorUnexpectedResponse` y saldría con 1, cuando hoy sale con 0. No se corrige aquí porque implicaría cambiar el protocolo/`mc_types`, que está fuera de alcance.
- **A1, mensaje del daemon multilínea:** se muestra tal cual (recortado). Si trae saltos de línea, el informe tendrá varias líneas; es aceptable.
- **Timing de Windows con puerto cerrado:** en loopback, `connect` tarda unos 2 s en devolver "refused". Ya pasa en el test existente.
- **`dead_code` en `tests/common/mod.rs`:** sin `#![allow(dead_code)]` (con comentario), `clippy -D warnings` falla.
- **Cambio de forma de `ErrorIoConnectingToDaemon` / `ErrorSendingMessage`** (de tupla a struct, sin `#[from]`): solo se construyen en `client.rs`. Si algún `?` dependía del `From`, el compilador lo señala.
- **Cambio en `mc_config`:** cambia la primera línea del error de arranque del daemon. La causa sigue saliendo en `Caused by:` de `anyhow`.
- **Quitar `config 0.14`:** reescribe parte de `Cargo.lock`, que hay que commitear junto al `Cargo.toml`. No se ha encontrado ningún uso oculto; si lo hubiera, `cargo build --workspace` falla en el paso 4.

## Preguntas abiertas
Todas respondidas por el humano. Se registran las decisiones:
1. Mensaje de `mc_config` que repite su causa → **aprobada la opción (a)**: `#[error("failed to build config")]` sin `{0}`, manteniendo `#[from]` como `source()`. Además, se quita `config = "0.14"` (sin uso) de `crates/mc_cli/Cargo.toml` (paso 4).
2. Uso de `colored` → **aprobado**: solo códigos de color vía `Color::to_fg_str()`, SGR literales para negrita, tenue y reset, y color solo en las etiquetas.
3. Sin subcomando con otros flags → **confirmado**: ayuda en stderr y código 2, antes de cargar la config.
4. Spinner en errores → **se deja como está**.
5. (Ampliación A1) `success = false` del daemon → error en stderr con el formato del report y código 1, mediante `ErrorDaemonResponse` (paso 2, CA-A1).
6. (Ampliación A2) `success = true` con payload que no corresponde al comando → error en stderr con el formato del report y código 1, mediante `ErrorUnexpectedResponse { command, got }`, sin pista (paso 3, CA-A2). Se elimina la limitación que figuraba en Riesgos.
