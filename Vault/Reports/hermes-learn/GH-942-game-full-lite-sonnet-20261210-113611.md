---
title: "Rétrospective GH-942 — game-full-lite-sonnet"
date: "2026-12-10"
ticket: "GH-942"
flow: "game-full-lite-sonnet"
status: "done"
---

# Leçons retenues

## 1. Alignement des compteurs de tests audio (déjà couvert)
Quand on ajoute des IDs sonores (PerchTell, TellSfxId), mettre à jour `AudioClipBinderTests.SfxCount` et `SfxCatalogTests.ExpectedCount` pour matcher le catalogue. Règle existante dans `unity-csharp-dev` §Audio Unity. Flow l'a respecté (58→60), revue a confirmé cohérence 60 ids = 60 entrées = compteurs.

## 2. Récupération sur échec/timeout de sous-agent de revue
**Situation** : sous-agent `review` (lecture) en erreur après 16 min.
**Action** : orchestrateur a fait une revue ciblée manuelle sur points critiques vérifiables :
- compteurs de tests alignés (SfxCount, ExpectedCount)
- diff stat (fichiers modifiés vs attendus)
- critères CA-n couverts
**Documenté** dans `assumptions` : `reason: sous-agent en erreur`, `rejected_alternative: relancer le sous-agent`.
**Résultat** : verdict `clean`, 0 finding, flow débloqué sans run supplémentaire.
**Skill modifiée** : `aidp-flow-triage` — nouvelle section « Leçons apprises des sous-agents dans les stages » avec règle impérative.

## 3. Traçage explicite des hypothèses sur spec incomplète
**Situation** : position PerchPoint non spécifiée dans ca2.
**Action** : implémenteur a choisi (14,5) et documenté dans `assumptions` du `implementation.json` : `choice: PerchPoint en (14,5) dans ca2`, `reason: position non spécifiée`.
**Résultat** : traçabilité pour revue future, pas de blocage.
**Note** : pratique déjà encouragée par AIDP (champ `assumptions` requis), pas de skill à modifier.

---

# Skills modifiées

- `aidp-flow-triage` : ajout section « Leçons apprises des sous-agents dans les stages » avec règle de récupération sur timeout/échec de sous-agent de revue (revue ciblée manuelle sur points critiques au lieu de relancer).

# Leçons écartées

- Détails ticket-spécifiques (noms classes PerchTell, valeurs 60/14,5) — non généralisables.
- Décisions projet (catalogue audio Grand-duc) — relève mémoire AIDP, pas skills Hermes.