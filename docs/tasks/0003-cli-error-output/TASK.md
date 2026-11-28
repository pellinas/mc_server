# 0003 — Salida de errores del CLI legible y con código de salida coherente

## Objetivo
Que cuando el CLI falle, el usuario vea un mensaje claro en stderr, en lugar del volcado `Debug` de Rust, y que el código de salida permita distinguir un error de uso de un error en tiempo de ejecución.

## Contexto
- `main` devuelve `Result<()>`, así que Rust imprime los errores con `Debug`, p. ej. `Error: ErrorInvalidAddress { value: "foo", reason: "port is not a number" }`, y sale con código 1.
- Varios mensajes de `crates/mc_cli/src/error.rs` pierden la causa. `ErrorLoadingConfigFile` muestra "Error trying to load config file" sin decir qué falló. Otros la repiten: `ErrorIoConnectingToDaemon` incluye `{0}` y además la expone como `source()`.
- Sin subcomando (`mc` a secas), el CLI hace `error!("Not a valid command...")`. Como el logger solo se inicializa con `-v`, no imprime nada y sale con código 0.
- `crates/mc_cli/src/client.rs` (`send_request`) hace `panic!` en dos casos: si falla la lectura de la respuesta y si el daemon cierra la conexión sin responder. El usuario ve `thread 'main' panicked at ...` y código de salida 101, lo que se salta todo lo anterior.
- Esta tarea debe hacerse después de la 0002: los tests de la 0002 comprueban el contenido de los mensajes de dirección inválida.

## Decisiones (ya tomadas por el humano; tratarlas como requisitos)
- **D1 — Formato:** una línea `error: <mensaje>` en stderr, en minúsculas y sin colores (que los tests puedan comparar texto sin códigos ANSI).
- **D2 — Causas:** después de la línea principal, una línea `  causa: <mensaje>` por cada `source()` de la cadena. Ningún mensaje debe repetir el texto de su causa.
- **D3 — Códigos de salida:** `0` si todo va bien, `2` para errores de uso (dirección inválida, falta el subcomando; el mismo código que usa clap para argumentos incorrectos) y `1` para el resto (config, conexión, timeout, protocolo).
- **D4 — Mensajes:** se reescriben los `#[error(...)]` de `error.rs` en inglés, sin el prefijo redundante "Error" (p. ej. `failed to load config`, no `Error trying to load config file`). Los nombres de las variantes no cambian.
- **D5 — Sin subcomando:** se muestra la ayuda en stderr y se sale con código 2 (p. ej. con `arg_required_else_help` de clap).

## Alcance
Incluye:
- Cambiar cómo `main` informa de los errores y elige el código de salida.
- Reescribir los mensajes de `crates/mc_cli/src/error.rs` según D4.
- El caso sin subcomando (D5).
- Sustituir los `panic!` de `client.rs` por errores (`Err`) del `Error` del CLI. Para eso pueden añadirse las variantes que hagan falta.

No incluye:
- Timeouts de conexión o de lectura en `client.rs`.
- Cambiar la salida cuando todo va bien (spinners, colores, tablas de `status`, etc.).
- Cambiar el daemon, el protocolo TCP o cómo el CLI pinta los `TcpResponse` de error que devuelve el daemon.
- Añadir variantes de error nuevas, salvo las necesarias para D3 o para quitar los `panic!` de `client.rs`.
- Logging con `-v`.

## Criterios de aceptación
- [ ] CA1: `mc --address foo status` escribe en stderr una línea que empieza por `error: ` y contiene `foo`; no aparece en la salida el nombre de la variante (`ErrorInvalidAddress`) ni llaves `{ }` del formato Debug; sale con código 2.
- [ ] CA2: un fallo de conexión (dirección válida a un puerto cerrado) produce `error: ...` y al menos una línea `  causa: ...` con el error de E/S; sale con código 1.
- [ ] CA3: con una config que no se puede cargar (p. ej. `APP__CLIENT__PORT=abc` en el entorno), el mensaje incluye la causa del fallo de config, no solo "failed to load config"; sale con código 1.
- [ ] CA4: `mc` sin subcomando muestra la ayuda y sale con código 2.
- [ ] CA5: ningún mensaje de error repite el texto de su causa (en CA2, el error de E/S aparece una sola vez en toda la salida).
- [ ] CA6: `mc --help` y `mc --version` siguen saliendo con código 0, escriben en stdout y no imprimen nada que empiece por `error:`.
- [ ] CA7: no queda ningún `panic!`, `unwrap()` ni `expect()` en `crates/mc_cli/src/client.rs`. Si el daemon cierra la conexión sin responder, la salida es `error: ...` (sin `panicked`) y el código de salida es 1. Se prueba con un listener TCP local, en el propio test, que acepta la conexión y la cierra sin responder.

## Restricciones
- Sin dependencias nuevas (nada de `anyhow` ni `miette` en `mc_cli`; se sigue usando su `Error` con thiserror, según CLAUDE.md).
- Los tests que lanzan el binario se aíslan del entorno igual que en la 0002 (directorio temporal, sin `RUN_MODE` ni `APP__*` heredadas, salvo las que el propio test ponga).

## Código relevante
- `crates/mc_cli/src/main.rs`: `main` y el `match` de comandos
- `crates/mc_cli/src/error.rs`: variantes y mensajes
- `crates/mc_cli/src/cli.rs`: definición clap (para D5)
- `crates/mc_cli/src/client.rs`: los dos `panic!` de `send_request`
- `crates/mc_cli/tests/address_flag.rs`: helper `run()` aislado (tras la 0002), reutilizable

## Definición de terminado
- Todos los CA tienen test y pasan
- Suite completa, lint y formato en verde
- REVIEW.md con veredicto APROBADO
