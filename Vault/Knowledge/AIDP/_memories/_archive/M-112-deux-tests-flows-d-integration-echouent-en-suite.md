---
id: M-112
kind: gotcha
status: superseded
route: code
paths: []
tags:
- aidp-gateway
- tests
- integration
- flaky
- unity-lock
refs:
- session:a9df54b8-1da6-45a1-84a6-d93d9206d708
confidence: 0.7
evidence: 1
created: 2026-11-16T16:42:10Z
updated: 2026-12-12T12:06:05Z
---

# Deux tests flows:: d'intégration échouent en suite complète mais passent seuls

Dans la suite d'intégration aidp, unity_lock_flow::it_abort_of_the_holder_frees_the_editor_for_the_waiter et ownership::it_ticket_follows_the_run_with_the_flow_actor échouent à chaque passe complète (1019/1020) et passent isolément. Suspecter un état partagé entre tests (verrou de l'Editor, ordre d'exécution) avant de les croire cassés. Cause non identifiée.
