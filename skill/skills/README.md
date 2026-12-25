# Skills of the pipelines

Source of the skills that belong to one pipeline of this repository.

`aidp` and Claude read skills from `~/.claude/skills` only, never from this folder. After a change
here, copy the skill folder there:

```powershell
Copy-Item -Recurse -Force D:\AIDP\skill\skills\merge-review $env:USERPROFILE\.claude\skills\
```

| Skill | Used by |
|---|---|
| `merge-review` | `templates/legacy/merge-review.yaml` (et `merge-review-lite-*`), stage `review` (agent `merge-reviewer`) |
| `chat-display-test` | aucun pipeline : lancé à la main dans une session (`/chat-display-test`) pour vérifier l'affichage du chat |
