---
id: M-22
kind: lesson
status: active
paths: []
tags: []
refs:
- run:20261108-103613-2248
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-09T20:20:39Z
---

# PlacedItemsProbe exclut les objets inactifs : un PlacedItem à effet None ou déjà ramassé est absent de la sonde

Un PlacedItem dont l effet vaut None (clé ItemType inconnue) est désactivé dans Start, donc invisible pour placedItems. Pour tester l absence de visuel, poser un item statique valide (ex. Gold). Les clés LDtk réelles sont Dent, Coeur_de_galette, Bobinette (pas Tooth/Armor). Les saveId sans tiret évitent tout souci de parsing d assertion.
