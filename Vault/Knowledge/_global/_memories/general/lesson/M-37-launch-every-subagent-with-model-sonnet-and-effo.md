---
id: M-37
kind: lesson
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:16Z
updated: 2026-11-24T12:00:00Z
---

# Sous-agents : Haiku pour lire/chercher/git, Sonnet pour écrire ; paralléliser au maximum

Modèle des sous-agents : Haiku (effort low) pour lire, chercher, git et surveiller ; Sonnet pour écrire et corriger le code et les tests. Jamais le modèle Opus hérité. La règle de répartition fait foi dans aidp M-71.

L'utilisateur veut aussi le travail réparti sur autant de sous-agents parallèles que possible, la session principale orchestrant.

**Why:** demande explicite de l'utilisateur : « parralélise le plus possible les taches, tu peux lancer autant de sub agent que tu veux ». La consigne initiale « sonnet low uniquement » (2026-11-06) a été remplacée par la répartition Haiku/Sonnet (2026-11-12).

Quand la fenêtre de tokens de l'utilisateur est basse, il plafonne le parallélisme (2026-11-06 : « 4 agents en parallèle » avec 10 % restants) : respecter le plafond, mettre le reste en file et lancer le suivant dès qu'un agent se termine.
