# Rétrospective d'apprentissage — flow AIDP terminé

**Ticket**: GH-912  
**Flow**: game-code-lite-sonnet  
**Statut final**: done

## Résumé

L'étape `implement` a complété son travail (PR #916 ouverte, réponse `reply.md` status=completed), mais aydp-gateway l'a échouée à cause du dépassement EXIT_GRACE (2s) par hermes acp au moment de l'`auto_close`. La résolution a été via `retry_step`, qui a repris le flow avec la branche et le PR existants.

## Preuves clés

- `evidence/incident.json`: timestamp 2026-12-08T20:17:25.259Z, step=implement, trigger=flow_failed
- `evidence/flow-journal.jsonl`: flow finished at 20:17:25, doctor diagnosed at 20:17:35
- `stages/executor/reply.md`: status=completed, PR #916 ouverte
- `stages/executor/report.md`: 2508 tests, 2501 passing, 7 red failures
- `stages/executor/result.json`: 0 critères non remplis, 0 spec_issues

## Leçons retenues

Aucune nouvelle leçon réutilisable identifiée. Le pattern "false failure after completed stage" lié à EXIT_GRACE est déjà documenté dans le skill `aidp-flow-triage` (section "False failure after completed stage on `hermes` ACP").

Les autres éléments (PR draft, Tests Unity IN_PROGRESS pendant le flow) sont des contextes spécifiques à ce ticket, pas des patterns récurrents nécessitant une règle système.

## Skills modifiées

Aucune - le skill `aidp-flow-triage` contient déjà l'information pertinente sur le comportement retry_step après un EXIT_GRACE timeout.

## Leçons écartées

- **PR en draft pendant le flow**: décision contextuelle acceptable ici, n'est pas un bug récurrent
- **Tests Unity IN_PROGRESS**: le flow a pu continuer car le gate `not_draft=not ok` mais `checks=not ok` (IN_PROGRESS) est un état intermédiaire valide
- **Réutilisation de PR existante**: pratique qui a fonctionné, mais documentée dans le skill `aidp-flow-triage`

```json
{"key": "GH-912", "skills_changed": [], "lessons": 0}
```