VEREDICTO: PASA

## Cobertura de criterios (criterio → test → resultado)
Tests de integración en `crates/mc_cli/tests/error_output.rs` (binario aislado con `common::run`/`run_with_env`, daemon falso con `TcpListener` local que lee la petición antes de cerrar). Unit tests ya existentes en `error.rs`, `report.rs`, `commands/mod.rs`.

- CA1 → `invalid_address_reports_usage_error` (primera línea `error: ` con `'foo'`, pista exacta, sin `ErrorInvalidAddress`/`{`/`}`, código 2) → OK
- CA2 → `connection_failure_reports_address_cause_and_hint` (dirección, `caused by:`, pista con dirección y `cargo run -p mc_daemon`, código 1) → OK
- CA3 → `config_failure_reports_cause_and_hint` (`APP__CLIENT__PORT=abc`; causa con `client.port`/`abc`, pista de config, código 1) → OK
- CA4 → `no_subcommand_shows_help_and_exits_2` (`mc` y `mc -v` con config rota: `Usage:`/`Commands:`, código 2, sin cargar config) → OK
- CA5 → `assert_causes_not_repeated` en CA2, CA3 y CA9 (cada causa aparece una vez en stdout+stderr); unit tests en `error::tests` → OK
- CA6 → `help_and_version_exit_0_on_stdout` → OK
- CA7 → `daemon_closing_without_response_is_an_error` (`error: ... closed the connection`, sin `panicked`, código 1) y `client_source_has_no_panics` (client.rs sin `panic!`/`unwrap(`/`expect(`) → OK
- CA8 → ausencia de `\x1b[` en stderr en CA1, CA2, CA3, CA9, CA-A1, CA-A2 (`assert_no_ansi`); `report::tests::should_color_*` y `colored_output_only_on_labels` (unit, existentes) → OK
- CA9 → `invalid_json_response_has_no_hint` (`error: invalid JSON`, `caused by:`, sin `hint:`, código 1) → OK
- CA-A1 → `daemon_failure_response_is_reported_and_exits_1` (primera línea exacta, sin hint/caused by/panicked, mensaje una vez, sin `-v`, código 1) → OK
- CA-A2 → `unexpected_payload_is_reported_and_exits_1` (status con payload op) y `unexpected_status_payload_for_stop_is_reported` (stop con payload status) → OK
- Regresión: `address.rs` y `address_flag.rs` (12 tests) sin cambios → OK

## Fallos (test — error — causa probable — fichero:línea)
Ninguno.

## Suite completa (resultado de tests, lint, formato)
- `cargo fmt --all --check`: sin diferencias.
- `cargo clippy --workspace --all-targets -- -D warnings`: sin avisos.
- `cargo test --workspace`: todo en verde (mc_cli: 37 unit, 12 address_flag, 11 error_output; mc_process 3 + 5; mc_types 5).

Pendiente fuera del alcance del tester: comprobación manual de colores en terminal real (DoD).
