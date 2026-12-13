---
id: M-363
kind: decision
status: active
route: code
paths: []
tags:
- audio-produce
- agy
- gemini
- lyria
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 2
supersedes: M-403
created: 2026-12-03T12:48:28Z
updated: 2026-12-12T12:07:27Z
---

# audio-produce : brief et génération via agy, Python pour musique et SFX

Le brief et la génération audio passent par le provider auto, agy (Gemini) en premier avec Claude en secours. La musique et les effets sonores restent produits par le script Python. Le rapport reste sur Claude car c'est lui qui crée la PR. Pour brancher Lyria plus tard, il suffit de modifier l'étape generate en gardant Python comme repli. Question ouverte (ex-M-403, musique native Gemini) : Lyria reste-t-il utilisable avec le provider Gemini ? Non vérifié.
