VEREDICTO: PASA

## Cobertura de criterios (criterio -> test -> resultado)
- CA1 (flag > config): `address::tests::resolve_prefers_flag_over_config`, `cli_parses_long_and_short_address_flag` (--address y -a) -> OK
- CA2 (sin flag usa config): `resolve_without_flag_uses_config`, `cli_address_is_none_by_default`, `tests/address_flag.rs::invalid_flag_is_not_masked_by_config` -> OK
- CA3 (formato invalido, error con el valor, sin conectar): `invalid_addresses_are_rejected_with_value_in_message` (8 casos), `resolve_rejects_invalid_flag_even_with_valid_config`, `tests/address_flag.rs::extra_invalid_forms_are_rejected`, y end-to-end contra el binario: `invalid_address_fails_with_value_and_does_not_connect`, `invalid_port_via_short_flag_fails_with_value` (exit != 0, stderr contiene el valor, no aparece "Getting status") -> OK
- CA4 (help): `help_does_not_show_old_default_and_mentions_config` y, contra el binario, `tests/address_flag.rs::help_has_no_old_default_and_mentions_config` (sin `0.0.0.0:8080` ni `[default:`, menciona config) -> OK
- CA5 (hostnames): `hostnames_are_accepted`, `bracketed_ipv6_is_accepted`, `port_limits_are_valid`, `tests/address_flag.rs::valid_forms_are_returned_unchanged` -> OK

Tests anadidos por QA: `crates/mc_cli/tests/address_flag.rs` (6 tests: 3 e2e sobre el binario sin daemon, 3 de API publica con casos limite extra: espacios, signo negativo, doble `:`, puerto con espacio o digitos no ASCII).

## Fallos
Ninguno.

Observacion (no bloqueante, ya listada en PLAN.md): `main` devuelve `Result`, asi que el error se imprime con `Debug` (`Error: ErrorInvalidAddress { value: ..., reason: ... }`). Incluye valor y motivo, por lo que CA3 se cumple.

## Suite completa
- `cargo fmt --all --check`: OK
- `cargo clippy --workspace --all-targets -- -D warnings`: OK
- `cargo test --workspace`: OK. mc_cli 10 unit + 6 integracion nuevos; mc_process 3+5; mc_types 5. Total 29 tests, 0 fallos (base develop: 13).
