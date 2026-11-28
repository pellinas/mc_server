VEREDICTO: PASA

## Cobertura de criterios (criterio → test → resultado)
Unitarios (`crates/mc_cli/src/address.rs`, del implementer) e integración (`crates/mc_cli/tests/address_flag.rs`, del tester):

- CA1 → `scheme_is_rejected_first`; e2e `new_invalid_forms_fail_without_connecting` (`tcp://localhost:7110`) → OK
- CA2 → `unbracketed_ipv6_is_rejected`; e2e (`::1:7110`) → OK
- CA3 → `bracket_forms`, `empty_port_is_missing_port` → OK
- CA4 → `hostname_syntax`, `hostnames_are_accepted` → OK
- CA5 → `whitespace_in_host` → OK
- CA6 → `strict_ipv4` → OK
- CA7 → `bind_addresses_rejected`; e2e (`0.0.0.0:7110`); `bind_address_is_no_longer_valid` → OK
- CA8 → `valid_forms_returned_unchanged` (unit), `valid_forms_are_returned_unchanged` (integración, sin `0.0.0.0:65535`, con los casos de CA8), `extra_invalid_forms_are_rejected`, `invalid_addresses_are_rejected_with_value_in_message` → OK
- CA9 → `every_rule_has_its_variant`, `reason_texts_are_distinct` → OK
- CA10 → no automatizable; lo revisa el reviewer (fuera de mi alcance)
- CA11 → `run()` con cwd en `tempfile::tempdir()` e `isolate` (sin `env_clear`); `inherited_app_vars_are_ignored`; `isolate_removes_run_mode_and_app_vars_case_insensitively`; `run_with_env_applies_extra_after_isolation` (demuestra que `APP__CLIENT__PORT=abc` sí rompería sin aislar; ahora exige además que la salida mencione `client.port` o `abc`) → OK
  - Verificación manual con entorno contaminado (`APP__CLIENT__PORT=abc RUN_MODE=nope cargo test -p mc_cli --test address_flag`, en Git Bash): 12 passed, 0 failed.
- CA12 → e2e con `-v` y `!contains("Attempting to establish TCP connection")` (`foo`, `127.0.0.1:99999`, `0.0.0.0:7110`, `::1:7110`, `tcp://localhost:7110`, `127.0.0.1:`); control positivo `valid_address_to_closed_port_attempts_connection` → OK

## Fallos (test — error — causa probable — fichero:línea)
Ninguno. `valid_forms_are_returned_unchanged` fallaba a propósito antes del paso 6 (`0.0.0.0:65535` → `BindAddress`) y ahora pasa.

## Suite completa (resultado de tests, lint, formato)
- `cargo fmt --all --check`: OK
- `cargo clippy --workspace --all-targets -- -D warnings`: OK
- `cargo test --workspace`: OK (mc_cli: 22 unitarios + 12 integración; mc_process: 3 + 5; mc_types: 5; sin fallos)
- Limitación conocida (aceptada en PLAN): en Windows la capa de config del SO (`%APPDATA%`) no se aísla. Además la verificación manual se hizo en Git Bash, no en PowerShell.

## Ronda 2 (hallazgos bajos de REVIEW.md)
- `inherited_app_vars_are_ignored` ahora usa el helper común `isolated_cmd` (mismo aislamiento que `run_with_env`, incluidos `XDG_CONFIG_HOME`/`HOME` en Unix); las variables contaminadas se ponen antes de `isolate`.
- `run_with_env_applies_extra_after_isolation` exige que la salida contenga `client.port` o `abc`.
- Verificación manual CA11 repetida con `APP__CLIENT__PORT=abc RUN_MODE=nope cargo test -p mc_cli --test address_flag`: 12 passed, 0 failed. fmt, clippy y `cargo test --workspace` en verde.

## Ronda 3 (IPv4 mapeada sin especificar)
VEREDICTO ronda 3: PASA

- Ampliación → e2e: `new_invalid_forms_fail_without_connecting` incluye ahora `[::ffff:0.0.0.0]:7110` (falla, la salida contiene el valor, no aparece el intento de conexión ni "Getting status"). Los tests unitarios de `BindAddress` mapeado son del implementer (commit 15b4319).
- Verificación manual CA11 con entorno contaminado (`APP__CLIENT__PORT=abc RUN_MODE=nope cargo test -p mc_cli --test address_flag`, Git Bash): 12 passed, 0 failed.
- `cargo fmt --all --check`: OK. `cargo clippy --workspace --all-targets -- -D warnings`: OK. `cargo test --workspace`: OK, sin fallos (mc_cli: 22 unitarios + 12 integración; mc_process: 3 + 5; mc_types: 5).
- Fallos: ninguno.
