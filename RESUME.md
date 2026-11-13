# Reprise (pause du 2026-11-08, nuit)

Aucun agent ne tourne. Daemon en marche (`powershell -NoProfile -ExecutionPolicy Bypass -File D:\AIDP\start-daemon.ps1`,
accès LAN par jeton `D:\AIDP\gateway\ui-token.txt`), **dispatcher en pause, `slots: 1`**. Sous-agents : Sonnet, effort low.
Publication : `bash D:/AIDP/sync-github.sh <dépôt> gamedev/p1-cleanup "<msg>"` pour aidp et le skill (jamais l'historique
local) ; `git push` normal pour aidp-studio et aidp-unity.

## Run réel #237 (état 2026-11-08 midi)
PR draft Litybe/PixelHood#250, branche `feat/GH-237` (`ba62108`). Checkout principal revenu sur `main`.
`unity-fix` puis `unity-test` (pont fichier, sans MCP) : compile OK, EditMode 962/962, CA-1 à CA-6 verts par
`PlaytestBridge`. PlayMode : 5 échecs `ScenarioPlayModeTests` (NRE `Camptfire.Start`, `Camptfire.cs:57`,
`GameManager.Instance.PlayerController` nul sous le runner). Issue en `aidp:fixing`.
Le nouveau circuit flow sur checkout principal (checkout/restore/verrou) n'a pas encore tourné sur un vrai run.
`art-import` / `map-test` dépendent encore du MCP (bloqués en headless).

Restes : §12 du plan + contrôle d'auth `claude` avant lancement ; adoption d'une PR ouverte qui empêche de relancer un flow.
