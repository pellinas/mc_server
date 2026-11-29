# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build & Run

This is a Cargo workspace (edition 2024). Two binaries: `mc_daemon` (long-running server manager) and `mc_cli` (`mc` command that talks to the daemon over TCP).

```bash
# Build everything
cargo build

# Run the daemon (host process that owns the Minecraft JVM)
cargo run -p mc_daemon

# Run the CLI against a running daemon
cargo run -p mc_cli -- start
cargo run -p mc_cli -- status
cargo run -p mc_cli -- stop
cargo run -p mc_cli -- op --player Steve --op true

# Tests (integration tests live in crates/mc_process/tests)
cargo test -p mc_process
cargo test -p mc_process --test integration_test test_start_version_detection

# Docker (production-style: builds mc_daemon, runs it under Temurin JRE 21)
docker compose up --build
```

### Verificación (debe estar en verde antes y después de cada cambio)

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Los lints están definidos una sola vez en `[workspace.lints]` del `Cargo.toml` raíz y cada crate los hereda con `[lints] workspace = true`. Para silenciar un lint concreto usa `#[allow(clippy::…)]` en el sitio, con un comentario del motivo; no lo quites del workspace. `unsafe_code` está denegado: cualquier `unsafe` nuevo necesita `#[allow(unsafe_code)]` y un comentario `// SAFETY:`.

The daemon and CLI both call `McConfig::new()` at startup, so the CLI must be run from a working directory where the same config layer resolves (see Configuration below). The CLI's `--address` / `-a` flag is optional: if given, it takes priority over the `[client]` config and is checked by `mc_cli::address::validate_address` before any connection is attempted. Accepted forms: `host:port`, where, if the last dot-separated label of the host is all digits, the whole host must be a full dotted-decimal IPv4 (so `127.1`, `build.42`, `12345`, `0x7f.0.0.1` and `010.0.0.1` are rejected as `InvalidIpv4`); any other host must be an ASCII hostname (dot-separated labels of 1-63 chars from `[A-Za-z0-9_-]`, no leading/trailing `-`, no empty labels or trailing dot, max 253 chars); or `[ipv6]:port` (IPv6 must be bracketed; zone ids are rejected). Rejected outright: a scheme (`tcp://…`), whitespace in the host, and the unspecified/bind addresses `0.0.0.0` / `[::]` in any spelling, including the IPv4-mapped `[::ffff:0.0.0.0]`. The port is mandatory and must be decimal 1-65535. Each rejection carries its own `AddressReason`. The value is passed through unchanged and is not resolved at validation time; without the flag the address comes from `cfg.client.get_addr()` and is not validated. Example: `cargo run -p mc_cli -- --address 127.0.0.1:7110 status`.

## Architecture

The system is split across four crates that form a layered pipeline `CLI → TCP → Actor → ServerProcess → JVM`:

- **`mc_config`** — Layered config loader (defaults → OS config dir via `directories::ProjectDirs` → `config/{RUN_MODE}.toml` → `config/local.toml` → `APP__*` env vars). `RUN_MODE` defaults to `dev`. `McConfig` is shared by every crate; do not duplicate config structs elsewhere.
- **`mc_process`** — Owns the actual `java -jar` child process. `ServerProcess` exposes async ops (`start`, `stop`, `exec_command`, `op`, `get_metrics`) and three subscription channels: `state()` (watch), `version()` (watch), `logs()` (broadcast). It spawns two internal tasks per server lifetime: a **logger task** that parses stdout via `McLogParser` and drives state transitions, and a **reaper task** that awaits child exit and sets `Stopped`/`Crashed`. `bin/mock_java.rs` is the mock JVM used by integration tests — it emits Minecraft-shaped log lines so the parser/state machine can be exercised without a real server.
- **`mc_daemon`** — TCP server + actor. `tcp::server_loop` accepts connections, line-frames JSON (`tokio_util::codec::LinesCodec`) and translates each `TcpRequest` into a `DaemonCommand` sent over an mpsc channel. `actor::spawn_actor` is the **single owner** of the `ServerProcess`; all mutation goes through it. Long operations (Start/Stop) reply asynchronously: the actor returns immediately and a spawned task waits on `wait_for_state` with a timeout before sending the oneshot reply. This means new daemon commands must follow the same oneshot-reply pattern — never block the actor loop.
- **`mc_cli`** — Clap-based CLI. `commands::*::run` constructs a `TcpClient`, sends a typed `TcpRequest`, and renders the `TcpResponse`. The protocol types are re-used from `mc_daemon::protocol` — keep request/response shapes in sync there, not duplicated in the CLI.

### State machine (in `mc_process::state::ServerState`)

```
Stopped → Starting → Running
                       ↓
                    Stopping → Stopped
                       ↓
                    Crashed
```

Transitions are driven by parsed log events (`ServerEvent::Starting`, `Ready`, `Stopping`) in `ServerProcess::apply_state_transition`. `wait_for_state` in `mc_daemon/utils.rs` treats `Crashed` as a terminal failure (returns Err) **except** when waiting for `Stopped`, where `Crashed` is accepted as "no longer running."

### Log parsing

`McLogParser` expects Minecraft's `[HH:MM:SS] [thread/level]: msg` format. Unmatched lines become `ServerEvent::Unknown` with `level = "RAW"`. The Fabric-loader regex (`Loading Minecraft <ver> with Fabric Loader <ver>`) is how `McVersion` gets populated — if you target vanilla servers, you'll need to extend `detect_event`.

## Configuration

`config/dev.toml` and `config/prod.toml` are checked in. `config/local.toml` is git-ignored and overrides both. Env vars use the `APP__` prefix with `__` as the section separator: `APP__SERVER__PORT=…`, `APP__JAVA__XMX=4G`, etc. Three separate settings cover addresses: `[daemon] bind` (a `SocketAddr`, `APP__DAEMON__BIND`) is where the daemon listens, default `127.0.0.1:7110` and `0.0.0.0:7110` in prod/Docker; `[client] host/port` is where the CLI connects (the daemon never reads it); `[server] public_address` (optional free text, `APP__SERVER__PUBLIC_ADDRESS`) is what `mc start` shows as the address to use in Minecraft. The daemon reads `public_address` and sends it, with `server.healthcheck_port`, in the `Start` response (`StartData`); if it is missing the CLI shows `<host it connected to>:<healthcheck_port>`.

## Conventions

- Strings in error messages, comments, and log output mix English and Spanish. Match the surrounding file when editing.
- `anyhow::Result` in the daemon binary boundary; `thiserror`-based crate-local `Error` types inside `mc_process` and `mc_cli`. Don't replace one with the other without reason.
- The actor uses `oneshot::Sender<Result<…, String>>` for replies — errors are stringified at the actor boundary because they cross the TCP wire. Inside `mc_process`, keep the typed `Error`.
- `kill_on_drop(true)` is set on the child; do not remove it without arranging an alternative shutdown path.
- No `unwrap()` en código nuevo fuera de tests. Para invariantes reales (p. ej. una regex constante) usa `expect("motivo")`.

## Prohibido

- Hacer `git push`, merge, o borrar/reescribir ramas. El push y el merge los hace el humano.
- Leer o modificar `.env` y `config/local.toml` (secretos y overrides locales).
- Añadir dependencias sin justificarlo en el PLAN.md de la tarea.
- Cambiar los tipos de `mc_types` / el protocolo TCP sin que la tarea lo pida: CLI y daemon deben seguir siendo compatibles.
- Usar `sleep` fijos en tests para esperar estados; espera sobre el `watch` con timeout.

## Flujo de tareas con agentes

- La rama base es `develop` (no hay `main`). Cada tarea va en su propia rama `issue#<id>`, con el id de 4 dígitos de la carpeta de la tarea (p. ej. `docs/tasks/0001-cli-address-flag` → `issue#0001`). `/run-task` la crea desde `develop` si no existe.
- Las tareas viven en `docs/tasks/<id>-<slug>/`. Plantilla: `docs/tasks/_TEMPLATE.md`. Se lanzan con `/run-task docs/tasks/<id>-<slug>`.
- Artefactos: `TASK.md` (humano), `PLAN.md` (planner), `TEST_REPORT.md` (tester), `REVIEW.md` (reviewer). Cada agente escribe solo el suyo. Todos quedan commiteados en la rama de la tarea: el tester commitea el suyo, y el orquestador commitea `PLAN.md` y `REVIEW.md`.
- CLAUDE.md y `.claude/` solo se editan si `TASK.md` lo pide explícitamente.
- Commits de los agentes: Conventional Commits con el id de la tarea, p. ej. `feat(cli): honor --address flag (0001)`.
- Los `docs/NN-*.md` antiguos son specs de issues previos, no tareas de este flujo.
