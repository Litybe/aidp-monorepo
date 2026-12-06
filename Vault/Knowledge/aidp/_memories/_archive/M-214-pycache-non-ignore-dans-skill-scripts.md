---
id: M-214
kind: gotcha
status: archived
route: tooling
paths:
- skill/scripts/__pycache__
- .gitignore
tags:
- git
- gitignore
- python
refs:
- session:add36dc6-b15a-4585-80a4-b7c9cdf9f96b
confidence: 0.7
evidence: 1
created: 2026-11-26T19:15:20Z
updated: 2026-12-06T18:10:46Z
---

# __pycache__ non ignoré dans skill/scripts

Un fichier skill/scripts/__pycache__/*.pyc a été ajouté à un commit de la pipeline audio, puis retiré du commit. Il reste non suivi. Ajouter __pycache__ au .gitignore pour éviter que ça revienne lors d'un prochain commit.
