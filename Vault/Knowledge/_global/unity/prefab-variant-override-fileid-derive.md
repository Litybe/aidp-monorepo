---
type: note
domain: unity
tags: [prefab, variant, serialization, loot]
agents: [unity-issue-implementer, unity-pr-reviewer]
status: active
importance: 0.7
updated: 2026-11-13
source: run:20261113-124733-aaa8
---
# Override de variant : fileID dérivé du prefab source direct

## Règle
Un PrefabInstance ne peut viser qu'un objet de son prefab source direct (m_SourcePrefab), pas celui d'un grand-parent. Un objet imbriqué a dans le variant un fileID dérivé : (fileID du PrefabInstance XOR fileID source) & 0x7FFFFFFFFFFFFFFF.

## Pourquoi
Un override visant un fileID du grand-parent sous le guid du variant n'est jamais résolu, et Unity l'ignore sans erreur. Le composant reste alors à sa valeur par défaut.

## Comment vérifier
Grep du YAML du variant (les `target` doivent citer le fileID dérivé et le guid du source direct), ou test EditMode qui lit le composant après chargement du prefab.

## Evidence
- 2026-11-13 run:20261113-124733-aaa8: GH-436 (PR #442) : les 4 overrides DropHandler de WereWorlf.prefab visaient le fileID -887750554953040920 de BaseEnemy sous le guid de GroundEnemy ; corrigés vers 3025580981746839914. Le test WereWorlfPrefab_IsBzouCarrierWithGold6To10 n'a pas encore été exécuté pour confirmer.
