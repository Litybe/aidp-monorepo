---
id: M-54
kind: gotcha
status: archived
route: tooling
paths:
- bootstrap.ps1
tags:
- windows
- powershell
- cargo
- CARGO_TARGET_DIR
- install
refs:
- session:597f389a-8314-49d2-977c-b6a5e33082ac
confidence: 0.9
evidence: 1
created: 2026-11-12T17:17:15Z
updated: 2026-11-24T12:00:00Z
---

# bootstrap.ps1 cherche aidp.exe sous <repo>\target et ignore CARGO_TARGET_DIR

Quand CARGO_TARGET_DIR pointe ailleurs (ici D:\AIDP\target), bootstrap.ps1 echoue avec 'build succeeded but ...\target\release\aidp.exe not found' alors que la compilation a reussi. Contournement verifie : installer le binaire depuis CARGO_TARGET_DIR avec la fonction Install-AidpBinary (aidp --version repond 7.8.0). Eviter de relancer bootstrap.ps1 tel quel dans ce cas. Pour corriger durablement, faire lire CARGO_TARGET_DIR par le script.

Archivée le 2026-11-24 (audit des contradictions) : périmée, src/aidp/bootstrap.ps1 lit désormais $env:CARGO_TARGET_DIR.
