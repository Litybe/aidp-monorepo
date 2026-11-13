---
id: M-14
kind: lesson
status: active
route: art
paths: []
tags: []
refs:
- issue:GH-273
- run:20261109-161021-628c
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-10T07:34:26Z
---

# pixellab_fidelity.py échoue (exit 1) sur une icône réduite bien en deçà du rendu Pixellab ; ne pas traiter ce seul ex...

Un rendu Pixellab 24x32 réduit à une icône 6x8 donne shape ~0.75 et pixels ~0.23, donc exit 1, même quand l'icône est lisible et conforme au brief. Pour les formats plus petits que le rendu, le score de fidélité mesure la réécriture forcée, pas la qualité.

**Why:** GH-273 (icône Sanctuaire 6x8) : le finding major de fidélité a été posé sur un format qui ne peut pas reproduire le rendu.

**How to apply:** pour un asset plus petit que son rendu, juger la lisibilité (aperçu 1x, grille) et le brief, et noter le score de fidélité comme information, sans le bloquer seul.
