---
id: M-194
kind: preference
status: superseded
route: tooling
paths:
- D:\AIDP\bin
tags:
- desk
- daemon
- build
refs:
- session:8e6acd14-37f3-4d80-b3a5-44104245d933
confidence: 0.7
evidence: 6
created: 2026-11-22T10:29:44Z
updated: 2026-11-24T12:00:00Z
---

# Après un merge : ne pas rebuilder ni redémarrer le desk ou le daemon sans demande, et le signaler

Un merge ne met pas à jour les binaires installés (aidp.exe, aidp-desk.exe dans D:\AIDP\bin) ni le daemon en cours, qui continue de tourner sur l'ancien code. Les nouveautés ne sont visibles qu'après rebuild et redémarrage.

Règle de l'utilisateur (« pas de rebuild ») : après un merge ou une modification du desk, ne PAS reconstruire ni redémarrer le daemon ou le desk sans demande explicite. Le signaler dans le compte rendu de fin de session : les binaires installés et le daemon restent anciens tant qu'il n'y a pas de rebuild.

Redémarrer le daemon interrompt les flows en cours : toujours demander avant. Si l'utilisateur le demande : mettre à jour le repo local, reconstruire et réinstaller aidp avec bootstrap.ps1 dans D:\AIDP\bin, puis redémarrer le daemon et le desk.

Quand je dis que le desk n'a pas été modifié, le vérifier plutôt que le supposer.
