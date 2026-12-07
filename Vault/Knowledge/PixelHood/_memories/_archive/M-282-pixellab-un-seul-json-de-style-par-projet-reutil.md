---
id: M-282
kind: decision
status: superseded
route: art
paths:
- pixellab-pip-style.json
tags:
- pixellab
- pixellab-pip
- registre-personnages
refs:
- session:31308abc-e27b-459a-8c7c-386a9181625b
confidence: 0.9
evidence: 1
created: 2026-12-01T14:17:08Z
updated: 2026-12-01T14:17:08Z
---

# Pixellab : un seul JSON de style par projet, reutiliser les personnages deja crees

Le skill pixellab-pip lit un unique fichier pixellab-pip-style.json a la racine du projet avant chaque generation. Il contient le style, le registre des personnages (id Pixellab, image de reference, taille, couleurs, animations, dossier Unity). Avant de creer un personnage, chercher dans ce registre et reutiliser l'entree si elle convient.
