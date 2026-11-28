# PLAN — 0002 Endurecer la validación y los tests de `--address`

## Enfoque (3-5 líneas)
`validate_address` (`crates/mc_cli/src/address.rs`) se reescribe como una serie de comprobaciones en un orden fijo, solo con `std` (`Ipv4Addr`/`Ipv6Addr` y operaciones sobre `&str`/bytes). Cada regla devuelve su propia variante de un enum público nuevo de `mc_cli`, `AddressReason`, cuyo texto sale por `Display` (thiserror). `Error::ErrorInvalidAddress` pasa a ser `{ value: String, reason: AddressReason }`. Las firmas de `validate_address` y `resolve_address` no cambian, ni tampoco `mc_types`, el protocolo ni el log de `client.rs`. Los tests unitarios comparan variantes, no textos. CLAUDE.md:40 se reescribe con las reglas finales. El tester aísla del entorno el helper `run()` de `crates/mc_cli/tests/address_flag.rs` (cwd en un `tempfile::tempdir()` del sistema, sin `RUN_MODE` ni `APP__*`), comprueba "no conecta" con `-v` y añade un control positivo.

## Ficheros afectados (ruta — cambio)
- `crates/mc_cli/src/error.rs`:
  - Nuevo `pub enum AddressReason` con `#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]` y un `#[error("…")]` por variante.
  - `ErrorInvalidAddress { value: String, reason: AddressReason }`, con `#[error("Invalid daemon address '{value}': {reason}")]`. El texto es el mismo que hoy, solo cambia el tipo del campo.
  - El enum va aquí, junto a `Error`, que es quien lo contiene. Se importa como `mc_cli::error::AddressReason`.
  - Al campo se le llama `reason`, no `source`, y no lleva `#[source]`/`#[from]`. Así thiserror no lo trata como causa, y la 0003 (que imprime una línea `causa:` por cada `source()`) no lo duplica.
- `crates/mc_cli/src/address.rs`:
  - `invalid(raw, reason: AddressReason)`.
  - Reescribir `validate_address` (mismo nombre y firma; sigue devolviendo `raw.to_string()` sin modificar) con helpers privados.
  - Actualizar el doc-comment ("El host no se valida como IP" deja de ser cierto).
  - Ampliar `#[cfg(test)] mod tests` comparando variantes.
- `crates/mc_cli/Cargo.toml` — añadir `[dev-dependencies]` con `tempfile = "3"`. Justificación: lo permite TASK.md (Restricciones). Es solo de desarrollo, ya está en `Cargo.lock` (3.24.0, vía `mc_process`) y no entra ninguna crate nueva en el árbol. Hace falta para que el cwd temporal quede **fuera** del repo (ver Riesgos: `.env`).
- `CLAUDE.md` — solo la frase sobre `--address` de la línea 40 (lo autoriza TASK.md).
- `crates/mc_cli/tests/address_flag.rs` — **trabajo del tester**:
  - aislar `run()`;
  - añadir `-v` y la comprobación del log;
  - añadir el control positivo;
  - cambiar `valid_forms_are_returned_unchanged`, que hoy da `0.0.0.0:65535` por válida.
- No se tocan `client.rs`, `main.rs`, `cli.rs`, `mc_config`, `mc_types`, el protocolo ni el daemon. `ErrorInvalidAddress` solo se construye en `address.rs` (`invalid`), y ningún test de integración desestructura `reason`, así que el cambio de tipo no rompe nada fuera de `address.rs`.

## Pasos (numerados; cada uno con su verificación)

1. **`AddressReason` y el cambio de `ErrorInvalidAddress`** en `error.rs`, y adaptar `invalid()` en `address.rs`. Un motivo por regla. Los textos son una propuesta; lo que se exige es que sean claros y distintos. Las cuatro primeras filas conservan los textos de la 0001.

   | variante | texto `Display` propuesto | regla |
   |---|---|---|
   | `MissingSeparator` | `missing ':' separator (expected host:port)` | 0001 |
   | `EmptyHost` | `empty host` | 0001 |
   | `PortNotNumber` | `port is not a number` | 0001 |
   | `PortOutOfRange` | `port out of range 1-65535` | 0001 |
   | `MissingPort` | `missing port (expected host:port or [ipv6]:port)` | CA3 + decisión 2 |
   | `Scheme` | `do not include a scheme such as tcp://, expected host:port` | CA1 |
   | `UnbracketedIpv6` | `IPv6 addresses must be enclosed in brackets, e.g. [::1]:7110` | CA2 |
   | `UnclosedBracket` | `missing closing ']' (expected [ipv6]:port)` | CA3 |
   | `BracketNotIpv6` | `brackets must contain a valid IPv6 address` | CA3 |
   | `InvalidHostname` | `invalid hostname: ASCII letters, digits, '-' and '_' only, dot-separated labels of 1-63 characters not starting or ending with '-', no empty labels or trailing dot, at most 253 characters` | CA4 (único) |
   | `HostWhitespace` | `host contains whitespace` | CA5 |
   | `InvalidIpv4` | `numeric host must be a full dotted-decimal IPv4 address (a.b.c.d, no leading zeros or hex)` | CA6 |
   | `BindAddress` | `0.0.0.0 and [::] are listen addresses, not destinations; use 127.0.0.1 to reach a local daemon` | CA7 |

   - En este paso `invalid()` ya recibe `AddressReason`, y los cuatro usos actuales pasan a `MissingSeparator`, `EmptyHost`, `PortNotNumber` y `PortOutOfRange`. El crate compila aunque todavía no se usen las demás variantes: las variantes de un `pub enum` sin construir no generan `dead_code`.
   - Verificación: `cargo build -p mc_cli`, `cargo clippy -p mc_cli --all-targets -- -D warnings` y `cargo test -p mc_cli`, todo en verde. El comportamiento todavía no ha cambiado.

2. **Nuevo `validate_address`.** Orden de comprobación (la primera que falla decide el motivo):
   1. `raw.contains("://")` → `Scheme`. Va antes que todo lo demás (CA1).
   2. **Separar host y puerto**:
      - **Forma con corchetes** (`raw.strip_prefix('[')` es `Some(after)`): `after.split_once(']')`. Si es `None` → `UnclosedBracket` (`[::1:7110`). Con `(inner, rest)`: si `rest` está vacío o no empieza por `:` → `MissingPort` (`[::1]`, `[::1]7110`). Si no, `port = rest[1..]`, mejor con `strip_prefix(':')`. La estructura se valida antes que el contenido, así que `[localhost]` sin puerto da `MissingPort`.
      - **Forma sin corchetes**: `raw.rsplit_once(':')`. Si es `None` → `MissingSeparator`, como hoy (`localhost`, `""`).
   3. **Host con corchetes** (`inner`), en este orden:
      1. algún `char::is_whitespace` → `HostWhitespace` (CA5 dice "en cualquier posición");
      2. `inner.parse::<Ipv6Addr>()` falla → `BracketNotIpv6` (`[]`, `[localhost]`, y también la zona `%eth0`, que `Ipv6Addr` no acepta y queda fuera de alcance);
      3. `is_unspecified()` → `BindAddress` (`[::]`, `[0:0:0:0:0:0:0:0]`, `[::0]`). La ronda 3 amplía esta comprobación a la forma mapeada a IPv4 (ver "Ampliación (ronda 3)").
   4. **Host sin corchetes**, en este orden:
      1. `host.is_empty()` → `EmptyHost` (`:7110`).
      2. algún `char::is_whitespace` → `HostWhitespace`. Con esto, `"   :7110"` da este motivo en vez de `EmptyHost`. Sigue rechazado, que es lo que comprueban los tests de la 0001.
      3. `host.contains(':')` → `UnbracketedIpv6` (`::1:7110` deja el host `::1`; `a:b:80` deja `a:b`). Tiene que ir antes que la sintaxis de hostname, porque `:` tampoco es un carácter válido de hostname y CA2 exige el motivo de los corchetes.
      4. **IPv4 estricta (CA6)**: si la última etiqueta (`host.rsplit('.').next()`) no está vacía y es toda `is_ascii_digit`, entonces `host.parse::<Ipv4Addr>()`; si falla → `InvalidIpv4`. `Ipv4Addr::from_str` ya rechaza `127.1`, `1.2.3`, `999.1.1.1`, `0x7f.0.0.1` (falla por la etiqueta `0x7f`) y los ceros a la izquierda (`010.0.0.1`). Si es válida y `is_unspecified()` → `BindAddress`. Si es válida y no es la no especificada, se salta la sintaxis de hostname.
      5. **Hostname (CA4)**, si no era IPv4. Un único motivo, `InvalidHostname`, si falla cualquiera de estas condiciones (en un helper `fn is_valid_hostname(host: &str) -> bool`):
         - todos los bytes son `is_ascii_alphanumeric()`, `-`, `_` o `.` (esto descarta los no ASCII como `münchen.de`, y también `/`, `@`, `[`, `]`, `%`…);
         - `host.len() <= 253` (al ser ya ASCII, bytes y caracteres coinciden);
         - en `host.split('.')`, cada etiqueta mide entre 1 y 63 (así se rechazan `a..b`, `.a`, `a.` y una etiqueta de 64);
         - ninguna etiqueta empieza ni termina por `-` (`-a.com`, `a-.com`).
   5. **Puerto**:
      - vacío → `MissingPort` (`127.0.0.1:`, `[::1]:`; decisión 2);
      - algún byte que no sea dígito ASCII → `PortNotNumber` (`127.0.0.1:abc`, `+80`, `١٢٣`);
      - `parse::<u16>()` falla o da 0 → `PortOutOfRange`.
   6. `Ok(raw.to_string())`.

   Implementación: helpers privados pequeños, por ejemplo:
   - `fn split_host_port(raw) -> Result<(HostPart<'_>, &str)>`, con `enum HostPart<'a> { Bracketed(&'a str), Plain(&'a str) }`;
   - `fn check_bracketed(raw, inner)`;
   - `fn check_plain_host(raw, host)`;
   - `fn is_valid_hostname(host)`;
   - `fn check_port(raw, port)`.

   Sin `unwrap()` ni índices manuales: `strip_prefix`, `split_once`, `rsplit_once` y `rsplit` no pueden hacer panic.
   - Verificación: `cargo build -p mc_cli`, `cargo clippy -p mc_cli --all-targets -- -D warnings` y `cargo test -p mc_cli`. Los tests existentes siguen en verde salvo `tests/address_flag.rs::valid_forms_are_returned_unchanged`, que falla a propósito con `0.0.0.0:65535` hasta que el tester lo cambie en el paso 6.

3. **Tests unitarios en `address.rs`** (implementador, igual que en la 0001). Detalle en "Plan de tests". Un helper de test `fn reason_of(raw: &str) -> AddressReason` hace `match validate_address(raw) { Err(Error::ErrorInvalidAddress { reason, .. }) => reason, other => panic!("{raw:?}: {other:?}") }`. Las comprobaciones son `assert_eq!(reason_of(raw), AddressReason::X, "{raw}")`.
   - Verificación: `cargo test -p mc_cli --lib address`.

4. **`tempfile` como dev-dependency** en `crates/mc_cli/Cargo.toml`:
   ```toml
   [dev-dependencies]
   tempfile = "3"
   ```
   - Verificación: `cargo test -p mc_cli` compila y `git diff Cargo.lock` no añade ningún paquete nuevo (como mucho, la línea de dependencia en el bloque de `mc_cli`).

5. **CLAUDE.md:40.** Sustituir el paréntesis "(hostnames allowed, IPv6 only in brackets, port 1-65535)" por una descripción fiel. Propuesta:
   > The CLI's `--address` / `-a` flag is optional: if given, it takes priority over the `[client]` config and is checked by `mc_cli::address::validate_address` before any connection is attempted. Accepted forms: `host:port`, where host is either a full dotted-decimal IPv4 (`127.1`, hex and leading-zero forms are rejected) or an ASCII hostname (dot-separated labels of 1-63 chars from `[A-Za-z0-9_-]`, no leading/trailing `-`, no empty labels or trailing dot, max 253 chars); or `[ipv6]:port` (IPv6 must be bracketed; zone ids are rejected). Rejected outright: a scheme (`tcp://…`), whitespace in the host, and the unspecified/bind addresses `0.0.0.0` / `[::]`. The port is mandatory and must be decimal 1-65535. Each rejection carries its own `AddressReason`. The value is passed through unchanged and is not resolved at validation time; without the flag the address comes from `cfg.client.get_addr()` and is not validated.

   Se conservan la primera frase de la línea (la de `McConfig::new()`) y el ejemplo final. En la ronda 3 se ajusta la parte de las direcciones de escucha (ver "Ampliación (ronda 3)").
   - Verificación: `rg "IPv6 only in brackets" CLAUDE.md` no devuelve nada. El reviewer comprueba que cada regla del texto tiene su rama en `validate_address` y que el código no tiene reglas que el texto no mencione.

6. **Tests de integración (tester)** en `crates/mc_cli/tests/address_flag.rs`:
   - `run()` aislado:
     - `let dir = tempfile::tempdir()` en el temporal del sistema, **no** `CARGO_TARGET_TMPDIR` (ver Riesgos), y `.current_dir(dir.path())`. El `TempDir` tiene que seguir vivo hasta que termine `output()`.
     - Una función `isolate(cmd: &mut Command)` que reúne las claves de `std::env::vars_os()` **y** de `cmd.get_envs()` y hace `env_remove` de las que, en mayúsculas, son `RUN_MODE` o empiezan por `APP__`.
       - Se compara sin distinguir mayúsculas porque en Windows las variables no las distinguen y `config::Environment` compara el prefijo en minúsculas.
       - Mirar también `get_envs()` permite simular en un test una variable "heredada" poniéndola antes de llamar a `isolate`.
       - No usar `env_clear()`: en Windows el hijo necesita `SystemRoot` y otras variables para inicializar Winsock, y el control positivo abre un socket.
     - Opcional y recomendable, solo `#[cfg(unix)]`: `.env("XDG_CONFIG_HOME", dir.path()).env("HOME", dir.path())`, para aislar también la capa de config del SO. En Windows no se puede (ver Riesgos).
     - Dejar una variante `run_with_env(args, extra)` que aplique `extra` **después** de `isolate`. La 0003 la necesita para poner `APP__CLIENT__PORT=abc` a propósito.
   - **Qué buscan las aserciones de la salida.** Hasta la 0003 el error sale con `Debug` (`Error: ErrorInvalidAddress { value: "foo", reason: MissingSeparator }`), y después saldrá con `Display`. Por eso los tests e2e buscan **solo el valor recibido** (y `!success`).
     - No buscan el texto del motivo: con `Debug` no aparece.
     - No buscan el nombre de la variante de `AddressReason` ni `ErrorInvalidAddress`: el CA1 de la 0003 exige que el nombre de la variante desaparezca, así que esas aserciones se romperían.
     - Los valores de prueba en e2e no llevan `"`, `\` ni tabuladores, porque `Debug` los escaparía y el `contains` del valor fallaría.
   - Añadir `-v` a los tests e2e de dirección inválida y comprobar `!t.contains("Attempting to establish TCP connection")`. La comprobación de `Getting status` puede quedarse.
   - Control positivo nuevo (ver CA12).
   - `valid_forms_are_returned_unchanged`: cambiar `0.0.0.0:65535` por los casos de CA8.
   - Los valores que empiezan por `-` (p. ej. `-a.com:80`) no se pasan como argumento separado en e2e, porque clap los tomaría por un flag. O se usa `--address=-a.com:80`, o se dejan para los tests unitarios.
   - Verificación: `cargo test -p mc_cli --test address_flag`, y también con el entorno contaminado (ver CA11).

7. **Verificación final completa:**
   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

## Plan de tests (criterio de aceptación → test)

Unitarios en `crates/mc_cli/src/address.rs` (`mod tests`, implementador). Comparan la variante con `assert_eq!(reason_of(raw), AddressReason::X, "{raw}")`, no el texto. Cada entrada se elige para que viole **una sola** regla, o la primera según el orden del paso 2.

- **CA1** `scheme_is_rejected_first`: `tcp://localhost:7110` y `http://127.0.0.1:7110` → `Scheme`. Además, `tcp://[::1]:7110` → `Scheme` y no un motivo de corchetes, lo que demuestra que va primero.
- **CA2** `unbracketed_ipv6_is_rejected`: `::1:7110` y `a:b:80` → `UnbracketedIpv6`.
- **CA3** `bracket_forms`:
  - `[::1]:7110` es `Ok` e igual a la entrada.
  - `[::1:7110` → `UnclosedBracket`.
  - `[]:7110` y `[localhost]:7110` → `BracketNotIpv6`.
  - `[::1]`, `[::1]7110` y `[::1]:` → `MissingPort`, y además `!= PortNotNumber`.
- **Puerto ausente (decisión 2)** `empty_port_is_missing_port`: `127.0.0.1:` y `localhost:` → `MissingPort`; `127.0.0.1:abc` sigue dando `PortNotNumber`.
- **CA4** `hostname_syntax`:
  - Válidos (`Ok`): `localhost:7110`, `mc_daemon:7110`, `mc-server.local:7110`, `mc.example.com:7110`, un host de exactamente 253 caracteres y una etiqueta de exactamente 63.
  - Dan `InvalidHostname`:
    - `foo/bar:80`, `a@b:80`, `münchen.de:80`;
    - `-a.com:80`, `a-.com:80`;
    - `a..b:80`, `.a:80`, `a.:80`;
    - `"a".repeat(64) + ":80"`;
    - un host de 254 caracteres con etiquetas válidas (p. ej. `[a×63, a×63, a×63, a×62].join(".")`).
- **CA5** `whitespace_in_host`: ` localhost:7110`, `local host:7110`, `localhost\t:7110` y `[ ::1]:7110` → `HostWhitespace`.
- **CA6** `strict_ipv4`: `127.1:80`, `1.2.3:80`, `999.1.1.1:80`, `0x7f.0.0.1:80` y `010.0.0.1:80` → `InvalidIpv4`. `127.0.0.1:80` es `Ok`.
- **CA7** `bind_addresses_rejected`: `0.0.0.0:7110`, `[::]:7110` y `[0:0:0:0:0:0:0:0]:7110` → `BindAddress`. Además, `AddressReason::BindAddress.to_string()` contiene `127.0.0.1` (el motivo sugiere usarla). La ronda 3 añade las formas mapeadas a IPv4 (ver "Ampliación (ronda 3)").
- **CA8** `valid_forms_returned_unchanged`: `localhost:7110`, `mc.example.com:25575`, `mc_daemon:7110`, `127.0.0.1:1`, `127.0.0.1:65535` y `[::1]:7110` → `Ok(x) == x`. El test que ya existe, `invalid_addresses_are_rejected_with_value_in_message`, se mantiene y comprueba que `err.to_string()` (Display) contiene `'<entrada>'`. Junto con `tests/address_flag.rs::extra_invalid_forms_are_rejected`, cubre que "lo que ya se rechazaba sigue rechazándose".
- **CA9** `every_rule_has_its_variant`:
  - Una tabla `(entrada, variante esperada)` con al menos un caso por cada variante de `AddressReason`, incluidas las de puerto y formato de la 0001 (`localhost` → `MissingSeparator`, `:7110` → `EmptyHost`, `127.0.0.1:abc` → `PortNotNumber`, `127.0.0.1:0` → `PortOutOfRange`) y `MissingPort`.
  - Para que una variante nueva no se quede sin caso, la entrada de ejemplo se saca de una función con `match` exhaustivo sobre `AddressReason` (`fn sample(r) -> &'static str`, sin `_ =>`), que se recorre sobre un array `ALL` con todas las variantes. Si se añade una variante y no se incluye en `sample`, deja de compilar.
  - Test extra `reason_texts_are_distinct`: los `to_string()` de `ALL` metidos en un `HashSet` tienen el mismo tamaño que `ALL`, o sea, ningún texto se repite.

Integración en `crates/mc_cli/tests/address_flag.rs` (tester):

- **CA10** (CLAUDE.md): no se testea automáticamente. Lo comprueba el reviewer contra el código (paso 5).
- **CA11** (aislamiento):
  - Todos los tests que lanzan el binario pasan por el `run()` aislado (cwd en `tempfile::tempdir()` e `isolate`).
  - `inherited_app_vars_are_ignored`:
    - construye el `Command` y le pone `APP__CLIENT__PORT=abc` y `RUN_MODE=nope` **antes** de `isolate`;
    - lanza `-v --address foo status`;
    - comprueba `!success` y que la salida contiene `foo`. Sin aislamiento, la config fallaría antes de validar y el valor `foo` no aparecería en la salida, así que contenerlo demuestra que se llegó a la validación.
    - comprueba que no aparece `Attempting to establish TCP connection`.
  - Verificación manual con el entorno real contaminado, apuntada en TEST_REPORT.md. En PowerShell: `$env:APP__CLIENT__PORT='abc'; $env:RUN_MODE='nope'; cargo test -p mc_cli --test address_flag; Remove-Item Env:APP__CLIENT__PORT, Env:RUN_MODE`. Tiene que pasar.
- **CA12** (no conecta / control positivo):
  - Los tests e2e de dirección inválida se lanzan con `-v`: `foo`, `127.0.0.1:99999` y, añadidos, `0.0.0.0:7110`, `::1:7110`, `tcp://localhost:7110` y `127.0.0.1:`. Cada uno comprueba `!success`, que la salida contiene el valor recibido y que **no** contiene `Attempting to establish TCP connection`. No buscan el texto del motivo ni nombres de variantes (paso 6).
  - `valid_address_to_closed_port_attempts_connection` (control positivo):
    - `std::net::TcpListener::bind("127.0.0.1:0")`, leer `local_addr().port()` y hacer `drop` del listener;
    - lanzar `run(&["-v", "--address", &format!("127.0.0.1:{port}"), "status"])`;
    - comprobar que la salida **sí** contiene `Attempting to establish TCP connection` y que `!out.status.success()`;
    - no comprobar el texto ni el código exacto del error de conexión, porque la 0003 los cambia.
- Además: `valid_forms_are_returned_unchanged` con la lista de CA8, sin `0.0.0.0:65535`.

## Ampliación (ronda 3)
Alcance añadido por el usuario a partir del hallazgo bajo de REVIEW.md, ronda 2 (`crates/mc_cli/src/address.rs:62`). La dirección no especificada mapeada a IPv4 también es una dirección de escucha y se rechaza con `AddressReason::BindAddress`. El resto del plan ya está implementado y aprobado, y no cambia.

1. **Código** (`crates/mc_cli/src/address.rs`, `check_bracketed`, implementador). La condición de la línea 62 pasa de `ip.is_unspecified()` a:
   ```rust
   if ip.is_unspecified() || ip.to_ipv4_mapped().is_some_and(|v4| v4.is_unspecified()) {
   ```
   - Hay que usar `to_ipv4_mapped()` (solo `::ffff:a.b.c.d`) y **no** `to_ipv4()`, que también convierte las formas "compatibles con IPv4", hoy obsoletas: `::1` daría `0.0.0.1`, lo que confundiría la regla.
   - No hace falta variante nueva ni cambiar el texto de `BindAddress`. Sigue diciendo que son direcciones de escucha y sugiere `127.0.0.1`, y `reason_texts_are_distinct` no se ve afectado.
   - `check_plain_host` no cambia, porque las formas mapeadas solo pueden escribirse entre corchetes.
   - Verificación: `cargo clippy -p mc_cli --all-targets -- -D warnings` en verde.
2. **Test unitario `bind_addresses_rejected`** (implementador):
   - Casos nuevos → `BindAddress`: `[::ffff:0.0.0.0]:7110`, `[::ffff:0:0]:7110`, `[0:0:0:0:0:ffff:0:0]:7110` y `[::FFFF:0.0.0.0]:7110` (en mayúsculas).
   - Controles para comprobar que la regla no rechaza de más, que deben ser `Ok` e iguales a la entrada: `[::ffff:127.0.0.1]:7110` y `[::ffff:0.0.0.1]:7110`.
   - Verificación: `cargo test -p mc_cli --lib address`.
3. **Caso e2e** (tester; recomendable porque cuesta muy poco): añadir `[::ffff:0.0.0.0]:7110` a la lista de `new_invalid_forms_fail_without_connecting` en `crates/mc_cli/tests/address_flag.rs`. Igual que los demás, comprueba `!success`, que aparece el valor y que no aparece `Attempting to establish TCP connection`. El valor no tiene caracteres que `Debug` escape, así que el `contains` del valor funciona.
   - Verificación: `cargo test -p mc_cli --test address_flag`.
4. **CLAUDE.md:40 (CA10).** Hace falta ajustarlo: ahora dice "the unspecified/bind addresses `0.0.0.0` / `[::]`", y eso ya no describe todo lo que se rechaza. Cambiar ese fragmento por:
   > the unspecified/bind addresses `0.0.0.0` / `[::]` in any spelling, including the IPv4-mapped `[::ffff:0.0.0.0]`

   El resto de la línea queda igual.
   - Verificación: `rg "ffff:0.0.0.0" CLAUDE.md` encuentra la línea 40. El reviewer comprueba que el texto coincide con `check_bracketed` y `check_plain_host`.
5. **Verificación final**: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`.

## Riesgos
- **El motivo no se ve en consola hasta la 0003 (aceptado por el usuario).** `main` devuelve `Result` y Rust imprime el error con `Debug`. Con el enum, la salida será `Error: ErrorInvalidAddress { value: "foo", reason: MissingSeparator }`: se ve el nombre de la variante, no el texto de `Display`. TASK.md pide "un motivo claro". El nombre de la variante lo identifica, pero el texto completo solo saldrá cuando la 0003 imprima con `Display`. Por eso los tests e2e solo buscan el valor recibido.
- **Cambio de tipo público en `mc_cli`.** `ErrorInvalidAddress.reason` pasa de `&'static str` a `AddressReason`. Es un tipo interno de `mc_cli`: no afecta a `mc_types`, al protocolo ni al daemon, y ningún otro crate lo usa (solo se construye en `address.rs`).
- **`.env` de un directorio padre.** `McConfig::new()` llama a `dotenvy::dotenv()`, que busca `.env` en el cwd **y en sus directorios padre**. `CARGO_TARGET_TMPDIR`, que sugería la revisión de la 0001, está dentro del repo (`target/tmp`), así que cargaría el `.env` de la raíz y podría volver a meter variables `APP__*` en el hijo. Por eso se usa `tempfile::tempdir()` en el temporal del sistema. Queda un riesgo residual: en Windows `%TEMP%` cuelga del perfil de usuario, y un `.env` en `C:\Users\<u>\` también se cargaría. Se acepta.
- **Capa de config del SO.** En Windows `directories` saca la ruta de `RoamingAppData` del sistema (known folders), no de variables de entorno, así que un `config.toml` roto en `%APPDATA%\pllinas\mc_server\config\` seguiría afectando a los tests. CA11 no lo exige. En Unix se mitiga con `XDG_CONFIG_HOME`/`HOME` apuntando al tempdir (paso 6). Arreglarlo del todo exigiría no llamar a `McConfig::new()` cuando se pasa `--address`, que queda fuera de alcance.
- **Latencia del control positivo en Windows.** Conectar a un puerto cerrado de `127.0.0.1` tarda unos 2 s en Windows por los reintentos de SYN. No se cuelga, porque el RST siempre llega. Hay una carrera mínima: que otro proceso ocupe el puerto entre el `drop` y el connect; en ese caso el cliente conectaría y esperaría respuesta sin timeout (fuera de alcance). Es improbable y se acepta.
- **Cambio de comportamiento para usuarios.** Se rechazan entradas que antes llegaban a `connect` y a veces funcionaban: `127.1:7110`, `0.0.0.0:7110` en Linux, hosts cuya última etiqueta es numérica (`build.42`) e IDN. Lo pide la tarea, pero conviene mencionarlo en el commit.
- **El orden decide el motivo.** Si una entrada viola varias reglas, el motivo depende del orden del paso 2. Por ejemplo, `0.0.0.0:abc` da `BindAddress` y `host:7110:` da `UnbracketedIpv6`. Los tests de CA9 usan entradas que violan una sola regla, salvo cuando se prueba el orden a propósito (CA1).
- **Un solo motivo para CA4.** El texto de `InvalidHostname` resume todas las reglas, pero no dice cuál falló. Es la decisión del usuario.
- **ANSI con `-v`.** `FmtSubscriber` colorea el nivel y los campos, pero el texto `Attempting to establish TCP connection` sale seguido, así que el `contains` funciona.
- ~~**IPv4 mapeada sin especificar** (`[::ffff:0.0.0.0]`)~~. **Resuelto en la ronda 3**: se rechaza con `BindAddress` (ver "Ampliación (ronda 3)").

## Preguntas abiertas
Ninguna. Decisiones tomadas por el usuario (ya incorporadas al plan):
1. **Representación de los motivos:** enum público `AddressReason` en `mc_cli::error`, con su texto por `Display`. `ErrorInvalidAddress { value: String, reason: AddressReason }`. Los tests unitarios comparan variantes. Se acepta que, hasta la 0003, la consola muestre el nombre de la variante (`Debug`).
2. **Puerto vacío:** una sola variante, `MissingPort`, distinta de `PortNotNumber`, para `[::1]`, `[::1]7110`, `127.0.0.1:` y `[::1]:`.
3. **CA4:** un único motivo, `InvalidHostname`, que cubre caracteres, longitud total, longitud de etiqueta y guiones, con un texto que resume las reglas.
4. **Ronda 3:** la dirección no especificada mapeada a IPv4 (`[::ffff:0.0.0.0]` y formas equivalentes) se rechaza con `BindAddress`.
