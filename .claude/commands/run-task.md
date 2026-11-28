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
4. PARA. Enséñame el resumen de PLAN.md y sus preguntas abiertas. No sigas hasta que lo apruebe. Si al aprobar respondo a las preguntas abiertas o cambio algo, pásaselo al planner para que actualice PLAN.md; no lo edites tú.
5. Cuando lo apruebe, commitea el plan: `git add <carpeta>/PLAN.md` y `git commit -m "docs(tasks): plan (<id>)"`.
6. Lanza implementer.
7. Lanza tester. Si TEST_REPORT.md dice FALLA, vuelve a implementer pasándole el informe y repite tester.
8. Cuando el tester diga PASA, lanza reviewer. Después commitea REVIEW.md: `git add <carpeta>/REVIEW.md` y `git commit -m "docs(tasks): review round <n> (<id>)"`.
9. Si REVIEW.md dice CAMBIOS NECESARIOS, vuelve al paso 6 pasándole REVIEW.md.
10. Límite: 3 vueltas implementer → reviewer (cuentan también las vueltas por FALLA del tester). Si se supera, para y resúmelo.
11. Al acabar, comprueba con `git status --porcelain` que el árbol está limpio y dame: resumen de cambios, la rama, los commits (`git log --oneline develop..HEAD`), el veredicto de tests y de revisión, y cualquier desviación del plan. No hagas push ni merge.

Si un agente termina sin haber escrito su artefacto (PLAN.md, TEST_REPORT.md o REVIEW.md), no lo escribas tú con lo que te haya devuelto: para, dime qué ha pasado y qué habría que cambiar en su definición.

Tú no escribes código ni artefactos. Lo único que haces en git es crear la rama y commitear PLAN.md y REVIEW.md, porque el planner y el reviewer no hacen commits.

A cada subagente pásale siempre la ruta $ARGUMENTS; los artefactos son la única forma de comunicación entre ellos. Lanza los subagentes de uno en uno, espera a que termine cada uno y lee su artefacto antes de decidir el siguiente paso.
