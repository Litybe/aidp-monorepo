# Rétrospective GH-934 — Sons télégraphe Grand-duc

**Skills modifiés :** `unity-csharp-dev` (patch ajout règle audio)

**Leçons retenues :** 1

---

## Leçon 1 — Mise à jour des compteurs de sons Unity audio

Lors d'une modification d'un catalogue audio (`SfxCatalog.asset`) ou d'IDs sonores (`SfxIds.cs`, `TellSfxId`, `PerchTell`), mettre à jour les compteurs de tests associés (`AudioClipBinderTests.SfxCount`, `SfxCatalogTests.ExpectedCount`). Un test de comptage est la règle d'intégrité : il garantit que le nombre de sons dans le catalogue correspond au nombre de références dans le code. Oublier cette mise à jour génère un `need-fix` persistant, même si l'implémentation est fonctionnelle.

### Contexte
- Flow `game-code-lite-sonnet` : implémentation sons télégraphe (PerchTell, TellSfxId)
- `AudioClipBinderTests.SfxCount` ajusté 58→60
- 5 échecs EditMode non liés aux sons (prefabs testés sur autre chose)

### Skill modifié
`unity-csharp-dev` : section "Audio Unity" ajoutée avec cette règle.

---

## Leçons écartées

- Échecs de tests préexistants hors scope — déjà documenté dans `aidp-flow-triage` § "Échecs préexistants hors scope"
- Pas de nouvelle leçon spécifique au son du télégraphe — problème résolu sans pattern réutilisable