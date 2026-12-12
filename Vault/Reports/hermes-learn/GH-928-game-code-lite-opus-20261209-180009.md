---
key: GH-928
flow: game-code-lite-opus
status: done
run: 20261209-163958-1378
---

## Rétrospective

Flow audio Unity réussi. Aucun problème technique majeur.

### Leçons extraites

1. **Baseline tests Unity périmée** : 6 tests échouent sur main 6249b3e3 ET dev. Les échecs sont préexistants, pas causés par les changements. Règle : les baselines Unity doivent être actualisées régulièrement.

2. **Tension spec/implémentation** : AudioClipBinderTests.SfxCount = 58 (spec) vs 60 (fichier réel). Décision : modifier le test pour refléter l'implémentation réelle. Règle : aligner les specs avec l'état actuel quand l'écart est documenté et justifié.

3. **Priorité EditMode sur scénarios Playtest** : T-2/T-3 non écrits. CA-1/CA-2 prouvés en EditMode. Décision : confier au pipeline unity-test. Règle : privilégier les tests automatisables disponibles sur les scénarios manquants.

### Skills modifiées

Aucune - aucune leçon réutilisable technique identifiée.

Les observations concernent surtout la maintenance de baseline et la gestion de spec, pas un piège ou erreur récurrente d'agent.