# 0001 — Respetar el flag `--address` del CLI

## Objetivo
Que `mc --address <host:puerto> <comando>` conecte al daemon en esa dirección, en lugar de ignorar el flag. Sirve para hablar con un daemon que no está en la dirección configurada sin tener que tocar la config.

## Contexto
Hoy `Cli.address` (`crates/mc_cli/src/cli.rs`) tiene `default_value = "0.0.0.0:8080"`, pero `main.rs` lo ignora y usa siempre `cfg.client.get_addr()`. Además el default que muestra `--help` (`0.0.0.0:8080`) no coincide con el real (`127.0.0.1:7110` en `ClientCfg::default`), lo que confunde. CLAUDE.md documenta este comportamiento como conocido.

## Alcance
Incluye:
- Que `--address` (y `-a`) sea opcional y, si se pasa, tenga prioridad sobre la config.
- Validar el formato del valor antes de intentar conectar.
- Actualizar el párrafo de CLAUDE.md que dice que el flag se ignora.

No incluye:
- Cambiar la dirección en la que escucha el daemon (`mc_daemon`).
- Cambiar `ClientCfg`, el formato de la config o las variables `APP__*`.
- Cambiar el protocolo TCP o los comandos existentes.
- Refactorizar los `commands::*::run`.

## Criterios de aceptación
- [ ] CA1: con `--address 127.0.0.1:9000`, el CLI usa `127.0.0.1:9000` aunque la config diga otra dirección.
- [ ] CA2: sin `--address`, el CLI usa `cfg.client.get_addr()`, como ahora.
- [ ] CA3: un valor sin formato `host:puerto` (sin `:`, puerto no numérico, puerto fuera de 1–65535 o host vacío) produce un error claro que incluye el valor recibido, y no se intenta conectar.
- [ ] CA4: `mc --help` ya no muestra `0.0.0.0:8080` como valor por defecto, e indica que por defecto se usa la dirección de la config.
- [ ] CA5: los hostnames siguen siendo válidos (p. ej. `localhost:7110`), no solo IPs.

## Restricciones
- Sin dependencias nuevas.
- La resolución de la dirección tiene que poder testearse sin red ni daemon (p. ej. una función pura en `mc_cli` que reciba el flag y la config).
- Errores con el `Error` de `crates/mc_cli/src/error.rs` (thiserror), no con `anyhow`.

## Código relevante
- `crates/mc_cli/src/cli.rs`: definición de `Cli`
- `crates/mc_cli/src/main.rs`: donde se calcula `addr`
- `crates/mc_cli/src/error.rs`: tipo de error del CLI
- `crates/mc_config/src/lib.rs`: `ClientCfg::get_addr`

## Definición de terminado
- Todos los CA tienen test y pasan
- Suite completa, lint y formato en verde
- REVIEW.md con veredicto APROBADO
