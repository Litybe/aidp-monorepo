---
id: M-35
kind: lesson
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 2
created: 2026-11-09T22:21:16Z
updated: 2026-11-24T12:00:00Z
---

# On a large codebase (aidp: ~100k lines Rust), build a graphify graph first and navigate with graphify query/path/expl...

On a large codebase, build a graphify graph first (`/graphify <path>`), then navigate with `graphify query` / `path` / `explain` instead of chains of grep.

**Why:** on 2026-11-06, during the P1 cleanup of aidp (D:\AIDP\src\aidp), the user stopped a grep-driven dependency mapping and said: « réalise un graphify du projet, et utilise-le ensuite pour naviguer dedans, ça ira plus vite que des grep ».

**How to apply:** before a refactor or an impact analysis across many files, check for `graphify-out/graph.json` in the repo; build it if missing (code-only corpus = AST pass, no LLM cost), keep...
