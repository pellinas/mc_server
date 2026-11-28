# 0003 — Salida de errores del CLI legible, con pistas y código de salida coherente

## Objetivo
Que cuando el CLI falle, el usuario vea en stderr un mensaje claro: qué ha fallado, por qué y, cuando se sabe, qué hacer. Ahora mismo ve el volcado `Debug` de Rust. Además, el código de salida tiene que distinguir un error de uso de un error en tiempo de ejecución.

## Contexto
- `main` devuelve `Result<()>`, así que Rust imprime los errores con `Debug`, p. ej. `Error: ErrorInvalidAddress { value: "foo", reason: PortNotNumber }`, y sale con código 1.
- Varios mensajes de `crates/mc_cli/src/error.rs` pierden la causa. `ErrorLoadingConfigFile` muestra "Error trying to load config file" sin decir qué falló. Otros la repiten: `ErrorIoConnectingToDaemon` incluye `{0}` y además la expone como `source()`. Ningún error de conexión dice a qué dirección se intentó conectar.
- Sin subcomando (`mc` a secas), el CLI hace `error!("Not a valid command...")`. Como el logger solo se inicializa con `-v`, no imprime nada y sale con código 0.
- `crates/mc_cli/src/client.rs` (`send_request`) hace `panic!` en dos casos: si falla la lectura de la respuesta y si el daemon cierra la conexión sin responder. El usuario ve `thread 'main' panicked at ...` y código de salida 101.
- La 0002 ya está mergeada. `ErrorInvalidAddress` lleva un `AddressReason` con un motivo por regla. `AddressReason` es un campo, no un `#[source]`, así que no forma parte de la cadena de causas. Los tests de `crates/mc_cli/src/address.rs` comprueban que el mensaje contiene el valor entre comillas simples (`'foo'`); hay que mantener ese formato.
- El CLI ya depende de `colored` para la salida normal. `colored` decide si colorea según el entorno y stdout, no según stderr.

## Decisiones (ya tomadas por el humano; tratarlas como requisitos)
- **D1 — Formato y color:** el error se escribe en stderr. La primera línea empieza siempre por `error: `. Las etiquetas (`error:`, `caused by:`, `hint:`) se colorean solo si stderr es una terminal (`std::io::IsTerminal` sobre stderr) y `NO_COLOR` no está definida o está vacía. Colores: `error:` en rojo y negrita, `caused by:` tenue, `hint:` en cian. Solo se colorean las etiquetas, no el texto. Nada de emojis, cajas ni banners.
- **D2 — Causas:** después de la primera línea, una línea `  caused by: <mensaje>` por cada `source()` de la cadena, en orden. Ningún mensaje repite el texto de su causa.
- **D3 — Códigos de salida:** `0` si todo va bien, `2` para errores de uso (dirección inválida, falta el subcomando; el mismo código que usa clap para argumentos incorrectos) y `1` para el resto (config, conexión, timeout, protocolo).
- **D4 — Mensajes:** todos en inglés. Se reescriben los `#[error(...)]` de `error.rs` en minúscula y sin el prefijo redundante "Error": p. ej. `failed to load config`, no `Error trying to load config file`. Los nombres de las variantes no cambian, salvo que haga falta una variante nueva (ver Alcance).
- **D5 — Sin subcomando:** se muestra la ayuda en stderr y se sale con código 2 (p. ej. con `arg_required_else_help` de clap).
- **D6 — Pistas:** al final, como mucho una línea `  hint: <texto>`, solo en errores con una solución clara. Sin pista genérica para el resto. Pistas mínimas:
  - Dirección inválida: `pass --address as host:port, e.g. 127.0.0.1:7110, or omit it to use the [client] config`.
  - No se puede conectar con el daemon: `is mc_daemon running at <dirección>? Start it with 'cargo run -p mc_daemon' or 'docker compose up', or pass --address`.
  - La config no carga: `check RUN_MODE (default: dev), config/<RUN_MODE>.toml, config/local.toml and APP__* environment variables`.

Ejemplo de salida esperada (sin colores):
```
error: could not connect to daemon at 127.0.0.1:7110
  caused by: connection refused (os error 10061)
  hint: is mc_daemon running at 127.0.0.1:7110? Start it with 'cargo run -p mc_daemon' or 'docker compose up', or pass --address
```

## Alcance
Incluye:
- Cambiar cómo `main` informa de los errores (formato, color, causas, pistas) y elige el código de salida.
- Reescribir los mensajes de `crates/mc_cli/src/error.rs` según D4.
- Que los errores de conexión lleven la dirección que se intentó. Se puede añadir o cambiar una variante para guardar la dirección y el `io::Error` como `#[source]`.
- El caso sin subcomando (D5).
- Sustituir los `panic!` de `client.rs` por errores (`Err`) del `Error` del CLI, con las variantes que hagan falta.

No incluye:
- Timeouts de conexión o de lectura en `client.rs`.
- Cambiar la salida cuando todo va bien (spinners, colores, tablas de `status`, etc.).
- Cambiar el daemon, el protocolo TCP o cómo el CLI pinta los `TcpResponse` de error que devuelve el daemon.
- Cambiar los textos de `AddressReason`, que ya se revisaron en la 0002.
- Logging con `-v`.

## Criterios de aceptación
- [ ] CA1: `mc --address foo status` escribe en stderr una primera línea que empieza por `error: ` y contiene `'foo'`, seguida de la pista de dirección inválida (D6). No aparece en la salida el nombre de la variante (`ErrorInvalidAddress`) ni llaves `{ }` del formato Debug. Sale con código 2.
- [ ] CA2: un fallo de conexión (dirección válida a un puerto cerrado) produce `error: ...` con la dirección intentada, al menos una línea `  caused by: ...` con el error de E/S y la pista de conexión (D6), que incluye la misma dirección. Sale con código 1.
- [ ] CA3: con una config que no se puede cargar (p. ej. `APP__CLIENT__PORT=abc` en el entorno), la salida incluye la causa del fallo de config (no solo `failed to load config`) y la pista de config (D6). Sale con código 1.
- [ ] CA4: `mc` sin subcomando muestra la ayuda y sale con código 2.
- [ ] CA5: ningún mensaje repite el texto de su causa (en CA2, el texto del error de E/S aparece una sola vez en toda la salida).
- [ ] CA6: `mc --help` y `mc --version` siguen saliendo con código 0, escriben en stdout y no imprimen nada que empiece por `error:`.
- [ ] CA7: no queda ningún `panic!`, `unwrap()` ni `expect()` en `crates/mc_cli/src/client.rs`. Si el daemon cierra la conexión sin responder, la salida es `error: ...` (sin `panicked`) y el código de salida es 1. Se prueba con un listener TCP local, en el propio test, que acepta la conexión y la cierra sin responder.
- [ ] CA8 — Color:
  - Si se lanza el binario con stderr capturado (como en los tests), la salida de error no contiene ningún código ANSI (`\x1b[`).
  - Una función pura que decide si colorear, a partir de "stderr es terminal" y el valor de `NO_COLOR`, tiene tests para las cuatro combinaciones relevantes (terminal o no; `NO_COLOR` sin definir, vacía o con valor).
  - La función que formatea el error, llamada con color activado, produce códigos ANSI solo en las etiquetas `error:`, `caused by:` y `hint:`.
- [ ] CA9: los errores sin solución clara (p. ej. un JSON de respuesta que no se puede deserializar) no muestran línea `hint:`.

## Restricciones
- Sin dependencias nuevas: nada de `anyhow`, `miette` ni otros crates de informes de errores en `mc_cli`. Se sigue usando su `Error` con thiserror, según CLAUDE.md, y `colored`, que ya está, para los colores.
- No usar `colored::control::set_override` de forma global, porque afectaría a los colores de la salida normal en stdout. La decisión de color de los errores es independiente.
- Los tests que lanzan el binario se aíslan del entorno igual que en la 0002, reutilizando los helpers `run()` / `run_with_env()` de `crates/mc_cli/tests/address_flag.rs`, o moviéndolos a un módulo común de tests.

## Código relevante
- `crates/mc_cli/src/main.rs`: `main` y el `match` de comandos
- `crates/mc_cli/src/error.rs`: variantes y mensajes (`Error` y `AddressReason`)
- `crates/mc_cli/src/cli.rs`: definición clap (para D5)
- `crates/mc_cli/src/client.rs`: `TcpStream::connect` y los dos `panic!` de `send_request`
- `crates/mc_cli/tests/address_flag.rs`: helpers aislados `run()` / `run_with_env()`

## Definición de terminado
- Todos los CA tienen test y pasan
- Suite completa, lint y formato en verde
- REVIEW.md con veredicto APROBADO
- El humano ha comprobado a mano en una terminal real que los colores se ven (`mc --address foo status` y `mc status` sin daemon)
