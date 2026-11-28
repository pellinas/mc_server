# 0002 — Endurecer la validación y los tests de `--address`

## Objetivo
Que `--address` rechace, con un motivo claro, toda dirección que hoy pasa la validación pero falla al conectar o conecta a un sitio distinto del que el usuario cree. Además, cerrar los hallazgos de severidad baja de la revisión de la 0001 (`docs/tasks/0001-cli-address-flag/REVIEW.md`): CLAUDE.md debe describir lo que hace el código, y los tests de integración no deben depender del entorno de quien los ejecuta.

## Contexto
- `validate_address` (`crates/mc_cli/src/address.rs`) parte por el último `:` y solo comprueba que el host no esté vacío y que el puerto esté entre 1 y 65535. Eso deja pasar:
  - IPv6 sin corchetes (`::1:7110`) y hosts con `:` (`a:b:80`), que fallan al conectar. CLAUDE.md:40 dice "IPv6 only in brackets", lo cual no es cierto.
  - Caracteres que no pueden ir en un hostname (`foo/bar:80`, `a@b:80`, espacios).
  - Formas antiguas de IPv4 que el sistema operativo sí resuelve, pero a otra dirección: `127.1` → `127.0.0.1`, `1.2.3` → `1.2.0.3`, `0x7f.0.0.1` (hexadecimal).
  - URLs con esquema (`tcp://localhost:7110`). Con solo la regla de corchetes darían un error engañoso sobre IPv6.
  - `0.0.0.0` y `[::]`, que son direcciones de escucha (bind), no de destino. En Windows, conectar a ellas falla con un error confuso.
- `[::1]` sin puerto da ahora "port is not a number" en vez de "falta el puerto".
- El test `valid_forms_are_returned_unchanged` de `crates/mc_cli/tests/address_flag.rs` da `0.0.0.0:65535` por válida. Con esta tarea pasa a ser inválida, así que hay que cambiar ese test.
- Los tests de `address_flag.rs` lanzan el binario con el cwd en la raíz del repo. Así cargan `config/local.toml`, la config del SO, `.env` (vía `dotenvy`) y las variables `APP__*` / `RUN_MODE` de quien los ejecuta.
- "No intenta conectar" se comprueba porque no aparece el spinner `Getting status`. La señal real es el `debug!("Attempting to establish TCP connection")` de `crates/mc_cli/src/client.rs`, que solo sale con `-v`.
- `docker-compose.yml` usa `container_name: mc_daemon`: los nombres con `_` tienen que seguir siendo válidos.

## Alcance
Incluye:
- Reglas nuevas en `validate_address`, cada una con su propio motivo de error.
- Corregir la frase sobre `--address` en CLAUDE.md:40 para que describa las reglas finales. TASK.md autoriza esta edición de CLAUDE.md.
- Aislar del entorno los tests que lanzan el binario, cambiar cómo comprueban que no se conecta y actualizar el test que daba `0.0.0.0` por válida. Esto es trabajo del tester, porque son ficheros de tests.

No incluye:
- Cambiar cómo se imprimen los errores (`Debug` → `Display`) ni los códigos de salida. Eso es la tarea 0003.
- Validar la dirección que viene de la config (`cfg.client.get_addr()`).
- Resolver DNS o comprobar que el host existe.
- IPv6 con zona (`[fe80::1%eth0]:7110`), hostnames internacionales (IDN) o conversión a punycode: se rechazan sin más.
- Timeouts de conexión y lectura en `client.rs`.
- Dejar de cargar `McConfig::new()` cuando se pasa `--address`.

## Criterios de aceptación
Validación (cada caso inválido devuelve `ErrorInvalidAddress`, con el valor recibido en el mensaje y el motivo que se indica):

- [ ] CA1 — Esquema: si el valor contiene `://`, se rechaza con un motivo que dice que no hay que incluir el esquema. Esta comprobación va antes que las demás. Ejemplos: `tcp://localhost:7110`, `http://127.0.0.1:7110`.
- [ ] CA2 — IPv6 sin corchetes: un host que contiene `:` y no va entre corchetes se rechaza con un motivo que menciona los corchetes. Ejemplos: `::1:7110`, `a:b:80`.
- [ ] CA3 — Forma con corchetes:
  - `[::1]:7110` es válida.
  - `[::1:7110`, `[]:7110` y `[localhost]:7110` son inválidas: los corchetes tienen que estar cerrados y contener una `std::net::Ipv6Addr` válida.
  - `[::1]` y `[::1]7110` dan el motivo "falta el puerto" (o equivalente), no "el puerto no es un número".
- [ ] CA4 — Sintaxis de hostname. Un host que no es IP tiene que cumplir todo esto:
  - solo ASCII;
  - etiquetas separadas por `.`, de 1 a 63 caracteres cada una, con `[A-Za-z0-9_-]`, sin `-` al principio ni al final de la etiqueta;
  - 253 caracteres como máximo;
  - sin etiquetas vacías ni punto final.

  Válidos: `localhost`, `mc_daemon`, `mc-server.local`, `mc.example.com`. Inválidos: `foo/bar`, `a@b`, `-a.com`, `a-.com`, `a..b`, `.a`, `a.`, `münchen.de`, una etiqueta de 64 caracteres y un host de 254.
- [ ] CA5 — Espacios: un host con espacios en blanco en cualquier posición se rechaza. Ejemplos: ` localhost:7110`, `local host:7110`.
- [ ] CA6 — IPv4 estricta: si la última etiqueta del host es solo dígitos, el host entero tiene que ser una `std::net::Ipv4Addr` válida. Inválidos: `127.1`, `1.2.3`, `999.1.1.1`, `0x7f.0.0.1`, `010.0.0.1`.
- [ ] CA7 — Direcciones de escucha: `0.0.0.0` y `[::]` (y cualquier forma de la dirección no especificada, p. ej. `[0:0:0:0:0:0:0:0]`) se rechazan con un motivo que sugiere usar `127.0.0.1`.
- [ ] CA8 — Casos válidos que se devuelven sin modificar: `localhost:7110`, `mc.example.com:25575`, `mc_daemon:7110`, `127.0.0.1:1`, `127.0.0.1:65535` y `[::1]:7110`. Todos los casos que ya se rechazaban en la 0001 siguen rechazándose.
- [ ] CA9 — Cada regla (CA1–CA7, más las de puerto de la 0001) tiene un motivo distinto, y un test comprueba al menos un caso de cada una mirando el motivo, no solo que haya error.

Documentación y tests:

- [ ] CA10: CLAUDE.md describe las reglas reales de validación del host y del puerto, sin prometer nada que el código no haga.
- [ ] CA11: los tests que lanzan el binario se ejecutan con `current_dir` en un directorio temporal y sin `RUN_MODE` ni variables `APP__*` heredadas. Siguen pasando aunque quien los ejecute tenga, por ejemplo, `APP__CLIENT__PORT=abc` en el entorno.
- [ ] CA12: "no intenta conectar" se comprueba lanzando con `-v` y verificando que no aparece `Attempting to establish TCP connection`. Hay un test de control positivo: con una dirección válida a un puerto cerrado y `-v`, ese log sí aparece, para demostrar que la comprobación no pasa siempre.

## Restricciones
- Sin dependencias nuevas de producción. Nada de `regex` en `mc_cli`: la validación se hace con `std`, incluidos `Ipv4Addr` e `Ipv6Addr`. `tempfile` ya se usa como dev-dependency en `mc_process` y puede añadirse a `[dev-dependencies]` de `mc_cli`.
- No cambiar la firma pública de `validate_address` ni de `resolve_address`.
- No cambiar el texto del log `Attempting to establish TCP connection`, porque los tests dependen de él.

## Código relevante
- `crates/mc_cli/src/address.rs`: `validate_address` y sus tests unitarios
- `crates/mc_cli/tests/address_flag.rs`: tests de integración contra el binario, sobre todo `run()` y `valid_forms_are_returned_unchanged`
- `crates/mc_cli/src/client.rs`: el log `debug!` de intento de conexión
- `crates/mc_config/src/lib.rs`: capas de config que carga `McConfig::new()`
- `CLAUDE.md`: párrafo sobre `--address` (línea 40)

## Definición de terminado
- Todos los CA tienen test y pasan
- Suite completa, lint y formato en verde
- REVIEW.md con veredicto APROBADO
