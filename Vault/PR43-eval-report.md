# Évaluation PR 43 (token-audit) — ticket 590

Date 2026-11-22. Un seul run de chaque côté. Deux runs identiques peuvent différer de plusieurs pourcents.

## 1. Verdict
- Tokens (implement + review): coût 8,334 $ (référence) contre 7,978 $ (test), -4,3 %. Stage `test` du run de test non terminé : total complet non comparable.
- Qualité (notation en aveugle, diffs seulement) : critères CA-1 à CA-10 remplis des deux côtés, 0 bloquant, 0 majeur, 2 mineurs de chaque côté. La référence est un peu meilleure (diff plus petit, messages centralisés, GUID conservé au rebuild). Compilation, tests, playtest non vérifiés pour la PR de test.
- Recommandation provisoire : gain mesuré faible (-4 %) et dans le bruit ; ne pas conclure sur le mod (jamais mesuré, voir §4). Ne pas fusionner sur la base de ce seul run.

## 2. Tokens par stage
Colonnes : entrée / sortie / cache créé / cache lu. Référence = runs da9c (implement) et 5ea8 (review) ; test = 9924 et bda8. Modèles identiques (haiku / opus / sonnet / haiku).

| Stage | Compteur | Réf. | Test | Écart |
|---|---|---|---|---|
| prepare (haiku) | in | 10 | 12 | +20 % |
| | out | 4 415 | 4 955 | +12,2 % |
| | cache créé | 81 260 | 61 935 | -23,8 % |
| | cache lu | 293 679 | 456 192 | +55,3 % |
| plan (opus) | in | 28 | 32 | +14,3 % |
| | out | 23 170 | 22 445 | -3,1 % |
| | cache créé | 105 219 | 89 651 | -14,8 % |
| | cache lu | 974 337 | 1 449 623 | +48,8 % |
| implement (sonnet) | in | 64 | 38 | -40,6 % |
| | out | 27 136 | 19 980 | -26,4 % |
| | cache créé | 147 215 | 106 937 | -27,4 % |
| | cache lu | 3 603 924 | 2 021 109 | -43,9 % |
| report (haiku) | in | 12 | 10 | -16,7 % |
| | out | 6 171 | 5 450 | -11,7 % |
| | cache créé | 65 175 | 63 209 | -3,0 % |
| | cache lu | 409 769 | 384 440 | -6,2 % |
| review: prepare | out / cache lu | 5 208 / 380 373 | 6 208 / 458 988 | +19,2 % / +20,7 % |
| review: review (sonnet) | out / cache créé / cache lu | 7 911 / 80 968 / 849 987 | 5 958 / 76 634 / 1 062 385 | -24,7 % / -5,4 % / +25,0 % |
| review: verdict | out / cache lu | 5 168 / 210 443 | 3 554 / 258 943 | -31,2 % / +23,0 % |

Totaux run implement : coût 7,458 $ → 7,080 $ (-5,1 %) ; sortie 60 892 → 52 830 (-13,2 %) ; cache créé 398 869 → 321 732 (-19,3 %) ; cache lu 5 281 709 → 4 311 364 (-18,4 %).
Run review : 0,876 $ → 0,898 $ (+2,5 %).
Plan opus : 5,172 $ → 5,539 $ (+7,1 %) malgré moins de sortie : cache lu +49 %.
Stage `test` : référence 1,048 $ ; run de test 8f98 non terminé (prepare en cours, aucun coût).
Plus gros écart : implement (cache lu -1,58 M tokens). Le stage plan va dans l'autre sens (coût en hausse).
Limite : `aidp cost ticket GH-600` donne 2,830 $, incohérent avec `cost show` (7,98 $). Non élucidé.
Boucles de correction : 0 des deux côtés. Review : 1 tour, verdict done, 0 constat. Durée implement : 29 min 06 s (réf.) contre 25 min 26 s (test).

## 3. Qualité (aveugle ; X = PR 602 test, Y = PR 599 référence)
| Critère | Résultat |
|---|---|
| CA-1 à CA-10 | équivalent, tous remplis (preuves : scénarios ca1…ca8, tests EditMode) |
| Compile / nouveaux avertissements | non vérifié sur diff. Rapport du run test : compile_ok true |
| Tests EditMode / PlayMode | rapport run test : 4 échecs sur 1786, pré-existants ; PlayMode non lancé. Tests ajoutés : 15 méthodes des deux côtés (X ≈17 cas, Y 16) |
| Playtest | non vérifié (stage test non terminé) |
| Défauts | X : 2 mineurs (constantes au mauvais endroit dans `PlaytestNames.cs`, asset supprimé/recréé donc GUID perdu dans `BeatTestAssetBuilder.cs:103-104`). Y : 2 mineurs (`Game.Save.QuestStatus` redondant dans `SetQuestCommand.cs`, `CopySerialized` un peu lourd) |
| Conventions / périmètre | équivalent ; Y légèrement mieux (messages d'erreur en constantes). 33 fichiers des deux côtés, aucun hors sujet |
| Taille du diff | Y plus petit : 804 lignes contre 950 |
| Comptes rendus | non comparés (aucun dans les diffs) |

## 4. Incidents liés aux modifications
- Mod : non mesuré. Journaux `D:/tmp/aidp-mod-usage.jsonl` (411 lignes) et `C:/tmp/aidp-mod-usage.jsonl` (87) : `routed:true` = 0, `agentType` null sur 402 + 32 lignes, aucun champ « condensé » dans le journal. Le routage Haiku des Explore n'a donc jamais été observé ; le défaut du journal est `$TMPDIR` ou `/tmp`, pas `%TEMP%`.
- Les sorties condensées sont visibles dans la session interactive (« [condensed … full output in …] »), pas comptées dans le journal.
- Interdits de lecture, captures, règles du pilote : aucun incident constaté, mais non testés volontairement.
- Hook au syntaxe bash lancé sous PowerShell : « Le jeton ‘||’ n'est pas un séparateur d'instruction valide » (ParserError InvalidEndOfLine, provider mcp), de 13:19 à 13:52 UTC. Origine non établie.
- Réparation dans la même session : aucune ligne `repair`/`resume` dans le journal du daemon ; non testé.
- Étape `clean` du flow : « HTTP 409: worktree ... still in use after 3 attempts » (flow marqué done).

## 5. Partie B
| Étape | Résultat | Preuve |
|---|---|---|
| B1 cargo test aidp-core | passe | 578 passed, 0 failed |
| B1 aidp-gateway --no-fail-fast | passe (sortie tronquée après concurrency.rs) | lib 1580 passed ; les 5 scénarios listés `ok` |
| B2 aidp validate --all | passe | `{"failed":0,"ok":true,...,"total":32}` ; identique avec les skills installés |
| B3 test_unity_lane | passe | Ran 6 tests OK |
| B3 editor-log | passe sur le log réel (compile 0, shader 0, import 0) | comptage manuel identique. Non remontés : 31 `Assertion failed`, 3 `[SaveSystem] JSON de sauvegarde invalide`, 39 erreurs de licence 404 |
| B4 compile Unity, ScenarioParserTests, captureMaxWidth | non testé | |
| B5 interdits de lecture Library/Temp/obj | non testé | |
| B6 node --test mod | passe | 8/8 |
| B6 claude plugin validate | passe avec avertissements | pas de ligne d'installation dans le README ; pas de licence |
| B6 mod en session (condensation, routage, AIDP_MOD_CONDENSE=0, AIDP_MOD_ROUTE=0) | non testé | |
| B7 réparation même session | non testé | aucune relance de stage observée |

## 6. Défauts (du plus grave au moins grave)
1. Mod : `agentType` null sur la quasi-totalité des entrées, `routed:true` jamais vu (`skill/mod/hooks/route.js`) : routage non démontré.
2. `skill/scripts/unity_lane.py` (`LOG_KINDS`, ~l. 49-66) : `editor-log` ne couvre ni assertions ni exceptions d'exécution ; un log qui n'en contient que sortirait tout à 0.
3. `skill/mod/README.md` : pas de ligne d'installation ; pas de journal `routed`/condensé exploitable.
4. `aidp cost ticket` contredit `aidp cost show` (2,830 $ contre 7,98 $).

## 7. Effets de bord de la méthode (à connaître)
- Le daemon de test (`D:\AIDP-test\gateway`, port 3011) a aussi lancé GH-498 (art, run art-produce 9,49 $, PR brouillon #601), GH-354 et GH-237 après le passage de `slots` à 2. Dispatcher mis en pause ensuite.
- GitHub : #591 à #598 : `aidp:ready` → `aidp:blocked` (à restaurer). #600 = copie de #590. PR #602 brouillon (feat/GH-600). Le titre « test de comparaison » n'a pas été appliqué à #602.
- `D:\AIDP\bin\aidp.exe` = build PR 43 (sauvegarde `aidp.pre-pr43.exe`). Mod installé en scope user (marketplace local `aidp-local`).
- Premier essai via l'outil Workflow : bloqué en `prepare` (contexte de session hérité) ; non comparable, abandonné.

## 8. Addendum — run 20261122-135234-8f98 (unity-test) TERMINÉ
Flow GH-600 : étape `merge_approval` en `waiting_human` (rien mergé). Test round 1 : passed. Compile gate ok (0 erreur, 0 warning). 6 scénarios issue-600 (ca1, ca2, ca3, ca6, ca7, ca8) pass ; CA-4/5/9/10 couverts par EditMode pass. Mineurs : 6 PlayMode d'autres tickets (227-ca8, 347-ca9, 349-ca2, 400-repro, 461-ca1, 504-ca6), 3 dépendants de l'ordre (WoodcutterDeath), 3 échecs EditMode déjà présents sur main (MusicIntensity/MusicPlace). Référence 1390 : mêmes catégories (6 ko PlayMode, 3 ordre, 3 EditMode).
| Stage | in | out | cache créé | cache lu | USD | vs réf. 1390 |
|---|---|---|---|---|---|---|
| prepare haiku | 14 | 9 612 | 85 089 | 625 938 | 0,1736 | réf. 0,1342 (+29 %) |
| test sonnet | 44 | 11 257 | 89 576 | 2 183 525 | 1,1600 | réf. 0,9135 (+27 %) |
| TOTAL | | | | | 1,3336 | réf. 1,0476 (+27,3 %) |
Chaîne complète : référence 9,382 $ (7,458 + 0,876 + 1,048) ; test 9,313 $ (7,080 + 0,898 + 1,334) → -0,7 %. Cache lu chaîne : 8 491 121 → 8 901 143 (+4,8 %). Conclusion : sur la chaîne complète, aucun gain mesurable (dans le bruit) ; implement baisse, test et prepare/plan montent.
