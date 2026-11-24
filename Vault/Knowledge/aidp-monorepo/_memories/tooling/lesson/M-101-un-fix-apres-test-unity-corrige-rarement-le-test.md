---
id: M-101
kind: lesson
status: active
route: tooling
paths: []
tags:
- unity
- test-lane
- review-loop
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.7
evidence: 3
created: 2026-11-16T11:41:57Z
updated: 2026-11-24T12:00:00Z
---

# Un fix après test Unity corrige rarement le test

Constat de l'utilisateur : environ 8 fois sur 10, un fix déclenché par un test Unity ne corrige pas correctement le test. La pipeline crée alors un autre test, qui ne règle pas toujours le problème, et des tickets s'accumulent. Il faut analyser ce cas comme la boucle de review : faiblesse du flow de dev, critères non respectés.

Remède : le fix qui suit un test Unity échoué doit recevoir les échecs exacts du test, sans quoi il ne corrige pas le test. Analyser la lane test (fix avec Editor) séparément de la correction du code.
