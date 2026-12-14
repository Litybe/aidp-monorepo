---
id: M-424
kind: gotcha
status: active
route: code
paths:
- src/aidp
tags:
- tests
- integration
- models
- aidp-gateway
- flaky
- unity-lock
refs:
- session:0a8dabb9-2f1d-4e70-915d-673b491d11cb
- session:a9df54b8-1da6-45a1-84a6-d93d9206d708
confidence: 0.7
evidence: 2
supersedes: M-112
created: 2026-12-05T09:20:30Z
updated: 2026-12-12T12:07:20Z
---

# Tests d'intégration : 6 échecs préexistants sur main, sans lien avec les changements

Sur main (53155573), 6 tests d'intégration échouent sans rapport avec Hermès : 3 attendent les anciens noms de modèles (`sonnet` au lieu de `medium`) et le contrôle de sources signale `shared.rs`. Les vérifier contre main avant de conclure à une régression causée par une nouvelle modification. Tests à vérifier : unity_lock_flow::it_abort_of_the_holder_frees_the_editor_for_the_waiter et ownership::it_ticket_follows_the_run_with_the_flow_actor (passent seuls, échouent en suite complète 1019/1020) : suspecter un état partagé (verrou Editor, ordre d'exécution) avant de les croire cassés.
