VEREDICTO: APROBADO

## Hallazgos
| Severidad (bloqueante/alta/media/baja) | fichero:línea | Problema | Arreglo propuesto |
|---|---|---|---|
| baja | crates/mc_cli/src/address.rs:62 | `Ipv6Addr::is_unspecified()` solo es cierto para `::`. Por eso `[::ffff:0.0.0.0]:7110` (0.0.0.0 mapeada en IPv6) pasa la validación, aunque es tan dirección de escucha como `0.0.0.0`. `[::0.0.0.0]` sí se rechaza porque equivale a `::`. Es un caso raro, CLAUDE.md no promete rechazarlo y no es una regresión de esta ronda. Se me pasó en la ronda 1. | No bloquea; puede quedar para otra tarea. Si se quiere cerrar: `if ip.is_unspecified() \|\| ip.to_ipv4_mapped().is_some_and(\|v4\| v4.is_unspecified())` y añadir el caso a `bind_addresses_rejected`. |

## Comentarios generales (opcional, máx. 5 líneas)
Los 4 hallazgos de la ronda 1 están resueltos. (1) Ahora CLAUDE.md:40 enuncia la regla "si la última etiqueta es solo dígitos, el host entero tiene que ser una IPv4" con `127.1`/`build.42`/`12345`/hex/ceros a la izquierda como `InvalidIpv4`, igual que en `check_plain_host`. He contrastado cada frase con `check_bracketed`, `split_host_port` y `check_port` y no he visto ninguna promesa falsa. (2) `idx()` exhaustivo + `all_lists_every_variant_in_order`: el compilador obliga a tocar `idx`, y al lado está el aviso de subir `COUNT` y `ALL`. Queda un hueco: si se añade la variante solo en `idx` con índice 13, el test sigue pasando. Con `std` no hay forma de enumerar variantes, así que se acepta. (3) `isolated_cmd` reúne cwd, `isolate` y XDG/HOME para los dos caminos. (4) La aserción `client.port`/`abc` no es vacía: los argumentos (`-v status`) no contienen `abc`.
No hay cambios de producción en esta ronda. En local: `cargo fmt --check`, `cargo clippy -D warnings` y `cargo test --workspace` en verde (mc_cli 22 unitarios + 12 de integración).
