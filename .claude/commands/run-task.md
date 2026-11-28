---
description: Ejecuta una tarea completa con el equipo de agentes
argument-hint: <ruta a la carpeta de la tarea>
---
Ejecuta la tarea de $ARGUMENTS con el equipo de subagentes. Actúas como orquestador: no escribes código tú mismo.

1. Comprobaciones previas. Si alguna falla, para y dime cuál:
   - Existe $ARGUMENTS/TASK.md.
   - No hay cambios sin commitear fuera de $ARGUMENTS (`git status --porcelain`).
   - La base está en verde: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`. Si ya falla antes de empezar, para: el tester no podrá distinguir fallos nuevos de los previos.
2. Rama de la tarea. El id son los 4 dígitos con los que empieza el nombre de la carpeta (p. ej. `docs/tasks/0001-cli-address-flag` → `0001`). La rama es `issue#<id>`, p. ej. `issue#0001`. Mira la rama actual con `git branch --show-current`:
   - Si ya es `issue#<id>`, sigue.
   - Si es `develop` y la rama `issue#<id>` no existe, créala desde ahí: `git switch -c issue#<id>` (sin comillas).
   - Si es `develop` y `issue#<id>` ya existe, o si estás en cualquier otra rama, para y pregúntame. No cambies de rama por tu cuenta.
3. Lanza el subagente planner con la ruta de la tarea.
4. PARA. Enséñame el resumen de PLAN.md y sus preguntas abiertas. No sigas hasta que lo apruebe.
5. Lanza implementer.
6. Lanza tester. Si TEST_REPORT.md dice FALLA, vuelve a implementer pasándole el informe y repite tester.
7. Cuando el tester diga PASA, lanza reviewer.
8. Si REVIEW.md dice CAMBIOS NECESARIOS, vuelve al paso 5 pasándole REVIEW.md.
9. Límite: 3 vueltas implementer → reviewer (cuentan también las vueltas por FALLA del tester). Si se supera, para y resúmelo.
10. Al acabar, dame: resumen de cambios, la rama, los commits (`git log --oneline develop..HEAD`), el veredicto de tests y de revisión, y cualquier desviación del plan. No hagas push ni merge.

A cada subagente pásale siempre la ruta $ARGUMENTS; los artefactos son la única forma de comunicación entre ellos. Lanza los subagentes de uno en uno, en primer plano, y lee su artefacto antes de decidir el siguiente paso.
