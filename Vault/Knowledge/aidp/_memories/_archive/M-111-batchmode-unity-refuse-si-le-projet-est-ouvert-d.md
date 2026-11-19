---
id: M-111
kind: gotcha
status: archived
route: tooling
paths:
- C:\UNITY_PROJECT\PixelHood
tags:
- unity
- batchmode
- lockfile
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.7
evidence: 1
created: 2026-11-16T16:14:11Z
updated: 2026-11-18T19:48:12Z
---

# Batchmode Unity refusé si le projet est ouvert dans l'Editor

Unity refuse d'ouvrir un projet déjà ouvert par un autre process (Temp/UnityLockfile). Avec l'Editor ouvert sur C:\UNITY_PROJECT\PixelHood, un batchmode ne peut pas s'y lancer. Passer par l'Editor ouvert et le pont fichier. Ne pas copier le projet (~4 Go, trop lent sur HDD).
