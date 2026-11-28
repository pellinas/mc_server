# PLAN — 0001 Respetar el flag `--address` del CLI

## Enfoque (3-5 líneas)
`Cli.address` pasa a ser `Option<String>` sin `default_value`, con un texto de ayuda que dice que por defecto se usa la dirección de la config. Se añade un módulo nuevo `mc_cli::address` con dos funciones puras, `validate_address(&str)` y `resolve_address(Option<&str>, &ClientCfg)`, que validan el formato `host:puerto` con `std` (sin dependencias nuevas) y devuelven `crate::error::Error` (thiserror). `main.rs` llama a `resolve_address` una sola vez, antes del `match` de comandos, así que una dirección inválida corta la ejecución antes de crear cualquier `TcpClient`. Los tests son unitarios dentro de `mc_cli` (sin red ni daemon) e incluyen el render de `--help` con `clap::CommandFactory`.

## Ficheros afectados (ruta — cambio)
- `crates/mc_cli/src/cli.rs` — `address: String` con `default_value = "0.0.0.0:8080"` pasa a `address: Option<String>`, con `#[arg(short, long, value_name = "HOST:PORT", help = "...")]`. La ayuda debe decir que, si se omite, se usa la dirección de la config (`[client] host`/`port`). Se mantiene `-a`.
- `crates/mc_cli/src/address.rs` (nuevo) — `pub fn validate_address(raw: &str) -> Result<String>` y `pub fn resolve_address(flag: Option<&str>, client: &mc_config::ClientCfg) -> Result<String>`, más un `#[cfg(test)] mod tests`.
- `crates/mc_cli/src/lib.rs` — añadir `pub mod address;`.
- `crates/mc_cli/src/error.rs` — variante nueva, p. ej. `#[error("Invalid daemon address '{value}': {reason}")] ErrorInvalidAddress { value: String, reason: &'static str }`. Sin `#[from]`.
- `crates/mc_cli/src/main.rs` — cambiar `let addr = cfg.client.get_addr();` por `let addr = resolve_address(cli.address.as_deref(), &cfg.client)?;`. El resto queda igual.
- `CLAUDE.md` — reescribir la frase del párrafo de Build & Run que dice que `--address` se ignora: ahora es opcional, tiene prioridad sobre `[client]` de la config y se valida como `host:puerto`; sin el flag se usa `cfg.client.get_addr()`. Opcional: añadir un ejemplo `cargo run -p mc_cli -- --address 127.0.0.1:7110 status` en la lista de comandos.

No se tocan `mc_config` (`ClientCfg`), `mc_daemon`, `mc_types` ni `commands::*::run`. Sin dependencias nuevas: `clap` (con `derive`, que ya trae `CommandFactory`) y `mc_config` ya están en `crates/mc_cli/Cargo.toml`.

## Pasos (numerados; cada uno con su verificación)

1. **Variante de error.** Añadir `ErrorInvalidAddress { value: String, reason: &'static str }` en `error.rs`. El mensaje incluye el valor recibido entre comillas y el motivo.
   - Verificación: `cargo build -p mc_cli`.

2. **Módulo `address` con funciones puras.** Crear `crates/mc_cli/src/address.rs` y registrarlo en `lib.rs` como `pub mod address;`.
   - `validate_address(raw)`:
     1. `raw.rsplit_once(':')`. Si es `None` → error "missing ':' separator (expected host:port)".
     2. `host` vacío (o solo espacios, con `trim().is_empty()`) → error "empty host".
     3. `port` vacío o con algún carácter que no sea dígito ASCII (`!port.bytes().all(|b| b.is_ascii_digit())`) → error "port is not a number". Este chequeo explícito hace falta porque `u16::from_str` acepta un `+` delante (`"+80"`).
     4. `port.parse::<u16>()` falla (desbordamiento, > 65535) o da `0` → error "port out of range 1-65535".
     5. Si todo va bien → `Ok(raw.to_string())`, sin modificar el valor, para que los hostnames (`localhost:7110`) y las IPv6 entre corchetes (`[::1]:7110`) lleguen tal cual a `TcpStream::connect`, que resuelve DNS.
     - El host no se valida como IP: CA5 exige que los hostnames sigan siendo válidos.
     - Sin `unwrap()`: todo se resuelve con `match`/`?`/`ok_or`.
   - `resolve_address(flag, client)`: `match flag { Some(raw) => validate_address(raw), None => Ok(client.get_addr()) }`. La dirección de la config **no** se valida, para mantener el comportamiento actual (CA2).
   - Verificación: `cargo build -p mc_cli` y `cargo clippy -p mc_cli --all-targets -- -D warnings`.

3. **Flag opcional en `cli.rs`.** Cambiar a `pub address: Option<String>`, quitar `default_value` y añadir `value_name = "HOST:PORT"` y `help = "Daemon address (host:port). Defaults to the address from config ([client] host/port)"`. Los textos de `cli.rs` están en inglés, así que se mantiene el idioma.
   - Verificación: `cargo build -p mc_cli`. `cargo run -p mc_cli -- --help` no muestra `[default: 0.0.0.0:8080]` y sí el texto nuevo.

4. **Conectar en `main.rs`.** Importar `mc_cli::address::resolve_address` y sustituir la línea 29. La llamada queda después de `McConfig::new()?` y antes del `match &cli.command`, de modo que ningún `commands::*::run` (y por tanto ningún `TcpClient::send_request`) se ejecuta con una dirección inválida.
   - Verificación manual, sin daemon:
     - `cargo run -p mc_cli -- --address foo status` termina enseguida con un error que contiene `foo` y no muestra el spinner "Getting status..." ni, con `-v`, el log "Attempting to establish TCP connection".
     - `cargo run -p mc_cli -- -v --address 127.0.0.1:9000 status` intenta conectar a `:9000` (connection refused contra 127.0.0.1:9000).

5. **Tests unitarios** en `address.rs` (`#[cfg(test)] mod tests`). Detalle en "Plan de tests".
   - Verificación: `cargo test -p mc_cli`.

6. **Actualizar `CLAUDE.md`** (el párrafo de la línea 40, ver "Ficheros afectados").
   - Verificación: `rg "currently \*\*ignored\*\*" CLAUDE.md` no devuelve nada, y el párrafo describe la prioridad flag > config.

7. **Verificación final completa:**
   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

## Plan de tests (criterio de aceptación → test)

Todos en `crates/mc_cli/src/address.rs`, `mod tests`. No usan red, daemon ni `McConfig::new()`: el `ClientCfg` se construye a mano (`ClientCfg { host: "10.1.2.3".into(), port: 7110 }`, los campos son `pub`), así que no dependen del cwd ni de `config/local.toml`. Las pruebas de parseo usan `Cli::try_parse_from([...])` y las de ayuda `Cli::command().render_long_help().to_string()` (con `use clap::{CommandFactory, Parser};`).

- **CA1** (el flag tiene prioridad sobre la config):
  - `resolve_prefers_flag_over_config`: `resolve_address(Some("127.0.0.1:9000"), &cfg_con_10.1.2.3:7110)` == `Ok("127.0.0.1:9000")`.
  - `cli_parses_long_and_short_address_flag`: `Cli::try_parse_from(["mc", "--address", "127.0.0.1:9000", "status"])` y `["mc", "-a", "127.0.0.1:9000", "status"]` dan `cli.address == Some("127.0.0.1:9000")`. Encadenado con `resolve_address(cli.address.as_deref(), &cfg)` da `127.0.0.1:9000`.
- **CA2** (sin flag se usa la config):
  - `resolve_without_flag_uses_config`: `resolve_address(None, &cfg)` == `Ok(cfg.get_addr())` (`"10.1.2.3:7110"`).
  - `cli_address_is_none_by_default`: `Cli::try_parse_from(["mc", "status"])` da `cli.address == None`.
- **CA3** (formato inválido → error claro con el valor y sin conexión). Test parametrizado `invalid_addresses_are_rejected_with_value_in_message` sobre:
  - `"localhost"` (sin `:`)
  - `"127.0.0.1:abc"` (puerto no numérico)
  - `"127.0.0.1:+80"` (signo)
  - `"127.0.0.1:"` (puerto vacío)
  - `"127.0.0.1:0"` y `"127.0.0.1:65536"` (fuera de rango)
  - `":7110"` (host vacío)
  - `""` (vacío)

  Cada caso hace `matches!(err, Error::ErrorInvalidAddress { .. })` y comprueba que `err.to_string()` contiene el valor de entrada (para `""`, que contiene `''`). Hay además `resolve_rejects_invalid_flag_even_with_valid_config`: `resolve_address(Some("foo"), &cfg)` es `Err`.

  Que "no se intenta conectar" está garantizado por construcción: `resolve_address` es síncrona y pura y se ejecuta en `main` antes de cualquier `commands::*::run`. El reviewer lo comprueba leyendo `main.rs` y con la prueba manual del paso 4.
- **CA4** (la ayuda no muestra el default viejo y menciona la config):
  - `help_does_not_show_old_default_and_mentions_config`: el texto de `Cli::command().render_long_help()` no contiene `"0.0.0.0:8080"` ni `"default: "` en la línea de `--address`, y sí contiene `"config"` y `"--address"`.
- **CA5** (los hostnames son válidos):
  - `hostnames_are_accepted`: `validate_address("localhost:7110")` == `Ok("localhost:7110")` y `validate_address("mc.example.com:25575")` es `Ok`.
  - `bracketed_ipv6_is_accepted` (extra, no lo pide un CA): `validate_address("[::1]:7110")` es `Ok`.
  - Límites válidos: `"127.0.0.1:1"` y `"127.0.0.1:65535"` son `Ok`.

## Riesgos
- **Formato del error en consola.** `main` devuelve `Result<(), Error>`, y Rust imprime el `Err` con `Debug`, no con `Display`. Saldrá algo como `Error: ErrorInvalidAddress { value: "foo", reason: "missing ':' separator ..." }`. Incluye el valor y el motivo, así que cumple CA3, pero no es el mensaje `#[error(...)]`. Cambiar cómo `main` imprime los errores afectaría a todas las variantes y queda fuera de alcance (ver Preguntas abiertas).
- **IPv6 sin corchetes.** Con `rsplit_once(':')`, `::1:7110` pasa la validación (host `::1`, puerto `7110`), pero `TcpStream::connect` lo rechazará después con un error de IO. Es aceptable porque el alcance solo exige `host:puerto`. Con corchetes (`[::1]:7110`) funciona.
- **Validación más laxa que la de `SocketAddr`.** Hosts con espacios internos o caracteres raros pasan la validación y fallan al resolver DNS (error `ErrorIoConnectingToDaemon`). Es un compromiso deliberado para no rechazar hostnames válidos (CA5).
- **La config se sigue cargando con `--address`.** `McConfig::new()?` se ejecuta antes de resolver la dirección, así que una config rota hace fallar el CLI aunque se pase `--address`. Es el comportamiento actual y la restricción pide una función que reciba "el flag y la config", así que se mantiene (ver Preguntas abiertas).
- **Edición de `CLAUDE.md`.** La pide TASK.md, pero es un fichero de instrucciones del proyecto: puede que el implementador necesite el permiso explícito del humano para escribirlo.
- **Cambio de tipo de `Cli.address`.** Ningún otro crate lo usa (comprobado con grep: solo lo define `cli.rs` y no se lee en ningún sitio), así que no hay roturas externas.

## Preguntas abiertas
1. **¿Mostrar los errores con `Display` en lugar de `Debug`?** Por ejemplo, que `main` capture el `Err`, haga `eprintln!("{err}")` y termine con código ≠ 0. Mejoraría la claridad de CA3, pero cambia la salida de todos los errores del CLI. El plan **no** lo incluye salvo que el humano lo pida.
2. **¿Saltarse `McConfig::new()` cuando se pasa `--address`?** Así el CLI funcionaría desde cualquier directorio aunque la config no cargue. El plan mantiene la carga incondicional (comportamiento actual, mínimo cambio). Confirmar si se quiere la otra opción.
3. **IPv6.** ¿Basta con soportar la forma con corchetes (`[::1]:7110`)? ¿O hay que rechazar explícitamente las IPv6 sin corchetes con un error de validación? El plan solo garantiza la forma con corchetes.
