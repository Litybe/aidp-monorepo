---
aidp: artifact
flow: game-full-lite-sonnet
status: done
ticket: GH-940
timestamp: 2026-12-09T23:13:41+01:00
---

# Rétrospective GH-940 — game-full-lite-sonnet

## Résultat
Flow terminé avec statut \`done\`. PR #941 draft, 0 critères non remplis, 0 spec_issues.

## Leçons retenues

### 1. Vérification des échecs préexistants via \`unity_lane verify --ref main\`
Pour identifier les tests EditMode qui échouent de part et d'une autre base, utiliser \`unity_lane verify --ref main --filter '<noms;...>'\` plutôt que la baseline périmée. Cette méthode a prouvé que 5 échecs (FoxBrain, LadderRules, LockVisuals, PinCrow, SanctuaryRoomFix) étaient préexistents sur origin/main → verdict clean.

### 2. Compteurs Audio synchronisés
Lors de l'ajout d'IDs SFX, incrémenter les compteurs de tests associés (\`AudioClipBinderTests.SfxCount\`, \`SfxCatalogTests.ExpectedCount\`\). La règle existe dans \`unity-csharp-dev\` §7 — le flow l'a appliquée correctement (58→60).

## Skills modifiées

### \`aidp-flow-triage\`
- **Patch** : ajout explicite de \`unity_lane verify --ref main --filter '<noms;...>'\` dans la section "Échecs préexistants hors scope"
- **Pourquoi** : la procédure existante mentionnait la baseline mais pas comment vérifier objectivement les échecs préexistants. Le flow GH-940 a validé cette méthode.

## Leçons écartées

### .meta non suivis Unity lane bloquant checkout
- Mentionné dans les assumptions du review-fix mais pas une leçon réutilisable générique
- Problème spécifique à lane-dev, résolu manuellement dans ce ticket
- À documenter dans \`pixelhood-unity-playtest\` ".meta & Sprite Importer Traps" si récurrence
