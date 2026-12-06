---
id: M-324
kind: gotcha
status: active
route: code
paths:
- ProjectSettings/TimeManager.asset
tags:
- unity
- playtest
- git
refs:
- session:ba8188a5-eef0-41c3-a4f6-c0e0602cdd78
confidence: 0.7
evidence: 1
created: 2026-12-02T11:45:46Z
updated: 2026-12-02T11:45:46Z
---

# Les tests en Play peuvent laisser timeScale à 0

Après des tests de combat, ProjectSettings/TimeManager.asset peut rester avec timeScale à 0 et le jeu démarre figé. Restaurer ce fichier et les scènes/prefabs modifiés par les tests (git checkout) avant de jouer, sans toucher aux fichiers déjà modifiés avant la session.
