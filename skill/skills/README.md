# Skills of the pipelines

Source of the skills that belong to one pipeline of this repository.

Source unique des skills propres aux pipelines de ce dépôt.

Après un merge et `git pull --ff-only` dans `D:\AIDP`, `~/.claude/skills/<skill>` et
`~/.agents/skills/<skill>` doivent être des jonctions NTFS (ou symlinks) vers `D:\AIDP\skill\skills\<skill>`,
plutôt que des copies manuelles :

```powershell
New-Item -ItemType Junction -Path $env:USERPROFILE\.claude\skills\merge-review -Target D:\AIDP\skill\skills\merge-review
New-Item -ItemType Junction -Path $env:USERPROFILE\.agents\skills\merge-review -Target D:\AIDP\skill\skills\merge-review
```

| Skill | Used by |
|---|---|
| `merge-review` | `templates/legacy/merge-review.yaml` (et `merge-review-lite-*`), stage `review` (agent `merge-reviewer`) |
| `chat-display-test` | aucun pipeline : lancé à la main dans une session (`/chat-display-test`) pour vérifier l'affichage du chat |
