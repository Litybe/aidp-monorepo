---
id: M-193
kind: decision
status: active
route: art
paths:
- skill/templates/art-produce.yaml
- skill/templates/flows/game-art.yaml
tags:
- art-produce
- pixellab
- generate_reference
refs:
- session:0f456cb0-53ed-4987-82ee-68ab95b28e07
confidence: 0.9
evidence: 1
created: 2026-11-20T22:17:25Z
updated: 2026-11-20T22:17:25Z
---

# art-produce : suppression de generate_reference, la référence vient de l'issue

Le stage generate_reference est retiré de art-produce. La référence est fournie dans l'issue : generate_pixellab lit context.pixellab.ref_image, sinon context.references, et dépend directement de brief. Sans référence, le run reste blocked. Pourquoi : simplifier le flow de création d'art. Stages restants : prepare, brief, generate_pixellab, animate, report.
