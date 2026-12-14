---
id: M-245
kind: lesson
status: superseded
route: tooling
paths:
- Assets/Scripts/Tests/Editor/**
tags:
- tests
- unity-lane
refs:
- issue:GH-820
- pr:853
- run:20261130-072508-6cb0
confidence: 0.75
evidence: 1
created: 2026-11-30T15:10:42Z
updated: 2026-12-13T20:46:45Z
---

# Prouver par mutation un test de couverture via unity_lane.py sans toucher la branche

Pour montrer qu'un nouveau test échoue quand la règle est cassée : muter le fichier dans le worktree, sha=$(git stash create) (rien n'est ajouté à la pile de stash partagée), git checkout -- <fichier>, puis unity_lane.py verify --source <worktree> --ref $sha. Une mutation par run pour attribuer l'échec.
