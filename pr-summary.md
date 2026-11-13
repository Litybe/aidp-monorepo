<!-- unity-fix-summary round=1 -->
## Corrections de review — tour 1

| Commentaire | Décision | Détail |
|-------------|----------|--------|
| R1-01 (`AbilityCard.cs:116`) | ✅ corrigé | `572348f` |
| R1-02 (hors diff, `.meta` manquants) | ⛔ bloqué | Les `.meta` ne se génèrent qu'à l'import Unity ; l'éditeur n'est pas lancé par ce run. |

**Vérification** : compilation skipped (`unity.verify = skip`), tests skipped. Correctif relu à la main : `GameManager` est dans `namespace Game`, accessible depuis `Game.Sanctuary`.
**Actions manuelles dans l'éditeur** : ouvrir Unity sur la branche, laisser importer, commiter les `.meta` générés pour `Game/Sanctuary/`, `Interactable/Sanctuary/`, `UI/Sanctuary/` et `SanctuaryRulesTests.cs`, puis lancer les tests EditMode.
