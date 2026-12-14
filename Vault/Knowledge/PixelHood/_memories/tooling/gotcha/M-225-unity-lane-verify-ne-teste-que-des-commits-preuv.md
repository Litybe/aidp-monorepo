---
id: M-225
kind: gotcha
status: active
route: tooling
paths:
- Assets/**
- Assets/Scripts/Tests/**
- Assets/Scripts/Tests/Editor/**
tags:
- unity-lane
- tests
refs:
- issue:GH-681
- pr:759
- run:20261127-210104-5fbc
- issue:GH-669
- pr:676
- run:20261127-090628-d790
- issue:GH-820
- pr:853
- run:20261130-072508-6cb0
confidence: 0.9
evidence: 3
supersedes: M-217
created: 2026-11-27T21:34:49Z
updated: 2026-12-13T20:46:45Z
---

# unity_lane verify ne teste que des commits : preuve de mutation via ref temporaire

La lane fait git fetch du HEAD du checkout source : fichiers non commités non testés, run vert quand même. Committer avant verify et contrôler le champ sha du résultat. Preuve de mutation sans toucher la branche : muter le fichier dans le worktree, sha=$(git stash create), git update-ref refs/heads/tmp-mut <sha>, restaurer le fichier, unity_lane.py verify --ref tmp-mut --filter ..., puis git update-ref -d refs/heads/tmp-mut. Une mutation par run pour attribuer l'échec.
