---
id: M-83
kind: convention
status: archived
route: tooling
paths: []
tags:
- daemon
- prod
- tests
- desk
refs:
- session:054ead7a-484d-4c09-9d17-277a5b4a222b
confidence: 0.7
evidence: 1
created: 2026-11-13T23:52:15Z
updated: 2026-12-06T18:10:46Z
---

# Ne pas envoyer de POST au daemon de prod pendant les tests

Les actions Interrompre et Annuler sur la page Agents n'ont pas été testées, car le daemon tourne en prod et les POST y sont interdits. Tester l'UI avec des données simulées et ne pas déclencher d'écriture sur le daemon de prod sans accord explicite de l'utilisateur.
