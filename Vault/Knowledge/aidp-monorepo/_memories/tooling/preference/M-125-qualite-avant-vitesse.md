---
id: M-125
kind: preference
status: active
route: tooling
paths: []
tags:
- process
- quality
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 1
created: 2026-11-16T18:01:36Z
updated: 2026-11-25T16:13:20Z
---

# Qualité avant vitesse

Qualité > vitesse, toujours. Ne pas raccourcir une vérification ou une revue pour aller plus vite. L'utilisateur juge le flux actuel trop lent : les améliorations doivent viser le process global (boucles review/fix, tests), pas une baisse de qualité.

Conséquences pour le flow de dev :
- le dev doit arriver en review avec les critères remplis (les runs bouclent parce que les critères ne sont pas respectés dès l'implémentation) ;
- un seul fix doit clore tous les findings d'une passe de review ;
- ne pas accepter un fix qui ne corrige pas le problème, même si cela ralentit.
