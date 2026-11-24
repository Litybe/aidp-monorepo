---
id: M-78
kind: decision
status: active
route: code
paths: []
tags:
- desk
- terminal
- rust
- egui
refs:
- session:054ead7a-484d-4c09-9d17-277a5b4a222b
confidence: 0.7
evidence: 1
created: 2026-11-13T23:14:24Z
updated: 2026-11-24T12:00:00Z
---

# Terminal intégré : vrai shell via ConPTY, rendu egui maison

Le shell reste le vrai PowerShell, cmd, bash ou claude, lancé via ConPTY. L'affichage est refait avec alacritty_terminal et un rendu en grille egui, car egui ne peut pas héberger un terminal existant. Écarté : incruster la fenêtre console avec SetParent, trop fragile (focus, redimensionnement, DPI).

Décision confirmée par l'utilisateur le 2026-11-24 : on garde ConPTY + alacritty_terminal + rendu egui.
