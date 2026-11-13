---
id: M-5
kind: lesson
status: active
route: tooling
paths: []
tags: []
refs:
- issue:GH-253
- run:20261108-153229-4180
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:04Z
updated: 2026-11-10T07:34:46Z
---

# Vérifier le MCP Unity (ManageEditor GetState) avant de déclarer un import « headless »

L'import stage de GH-253 a noté « headless: no Unity MCP », mais le MCP Unity répondait en report. Avant de classer un import comme headless, appeler ManageEditor GetState ; ne pas reprendre une mention d'indisponibilité d'une étape précédente sans la revérifier.

**Why:** le verdict `played: null` de l'import venait d'une indisponibilité qui n'existait plus.
**How to apply:** en début d'étape Unity, tester le MCP d'abord ; si OK, jouer les animations au lieu de les marquer non jouées.
