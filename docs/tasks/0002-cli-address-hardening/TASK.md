# 0002 — Endurecer la validación y los tests de `--address`

## Objetivo
Cerrar los tres hallazgos de severidad baja de la revisión de la 0001 (`docs/tasks/0001-cli-address-flag/REVIEW.md`): que la validación rechace las direcciones que hoy solo fallan al conectar, que CLAUDE.md describa lo que hace el código, y que los tests de integración no dependan del entorno de quien los ejecuta.

## Contexto
- `validate_address` (`crates/mc_cli/src/address.rs`) parte por el último `:` y solo comprueba que el host no esté vacío. Por eso `::1:7110` (IPv6 sin corchetes), `a:b:80` o ` localhost:7110` pasan la validación y fallan después, al conectar, como `ErrorIoConnectingToDaemon`. CLAUDE.md:40 dice "IPv6 only in brackets", que no es cierto.
- Los tests de `crates/mc_cli/tests/address_flag.rs` lanzan el binario con el cwd en la raíz del repo. Así cargan `config/local.toml`, la config del SO, `.env` (vía `dotenvy`) y las variables `APP__*` / `RUN_MODE` de quien los ejecuta.
- "No intenta conectar" se comprueba porque no aparece el spinner `Getting status`. La señal real es el `debug!("Attempting to establish TCP connection")` de `crates/mc_cli/src/client.rs`, que solo sale con `-v`.

## Alcance
Incluye:
- Reglas nuevas de validación del host en `validate_address`, con su motivo de error.
- Corregir la frase sobre `--address` en CLAUDE.md:40 para que describa las reglas finales. TASK.md autoriza esta edición de CLAUDE.md.
- Aislar del entorno los tests que lanzan el binario y cambiar cómo comprueban que no se conecta. Esto es trabajo del tester, porque son ficheros de tests.

No incluye:
- Cambiar cómo se imprimen los errores (`Debug` → `Display`) ni los códigos de salida. Eso es la tarea 0003.
- Validar la dirección que viene de la config (`cfg.client.get_addr()`).
- Resolver DNS o comprobar que el host existe.
- Dejar de cargar `McConfig::new()` cuando se pasa `--address`.

## Criterios de aceptación
- [ ] CA1: un host que contiene `:` y no va entre corchetes se rechaza con un motivo que menciona los corchetes. Ejemplos: `::1:7110`, `a:b:80`.
- [ ] CA2: un host entre corchetes se acepta solo si los corchetes están cerrados y el contenido es una IPv6 válida (`std::net::Ipv6Addr`). `[::1]:7110` es válido; `[::1:7110`, `[]:7110` y `[localhost]:7110` no.
- [ ] CA3: un host con espacios en blanco en cualquier posición se rechaza. Ejemplos: ` localhost:7110`, `local host:7110`.
- [ ] CA4: siguen siendo válidos y se devuelven sin modificar `localhost:7110`, `mc.example.com:25575`, `127.0.0.1:1`, `0.0.0.0:65535` y `[::1]:7110`. Siguen siendo inválidos todos los casos que ya se rechazaban en la 0001.
- [ ] CA5: CLAUDE.md describe las reglas reales de validación del host y del puerto.
- [ ] CA6: los tests que lanzan el binario se ejecutan con `current_dir` en un directorio temporal y sin `RUN_MODE` ni variables `APP__*` heredadas. Siguen pasando aunque quien los ejecute tenga, por ejemplo, `APP__CLIENT__PORT=abc` en el entorno.
- [ ] CA7: "no intenta conectar" se comprueba lanzando con `-v` y verificando que no aparece `Attempting to establish TCP connection`. Hay un test de control positivo: con una dirección válida a un puerto cerrado y `-v`, ese log sí aparece, para demostrar que la comprobación no pasa siempre.

## Restricciones
- Sin dependencias nuevas. `tempfile` ya está disponible como dev-dependency en otros crates del workspace, así que puede añadirse a `[dev-dependencies]` de `mc_cli`.
- No cambiar la firma pública de `validate_address` ni de `resolve_address`.
- No cambiar el texto del log `Attempting to establish TCP connection`, porque los tests dependen de él.

## Código relevante
- `crates/mc_cli/src/address.rs`: `validate_address` y sus tests unitarios
- `crates/mc_cli/tests/address_flag.rs`: tests de integración contra el binario, sobre todo `run()`
- `crates/mc_cli/src/client.rs`: el log `debug!` de intento de conexión
- `crates/mc_config/src/lib.rs`: capas de config que carga `McConfig::new()`
- `CLAUDE.md`: párrafo sobre `--address` (línea 40)

## Definición de terminado
- Todos los CA tienen test y pasan
- Suite completa, lint y formato en verde
- REVIEW.md con veredicto APROBADO
