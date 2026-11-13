#!/usr/bin/env bash
# Publie l'état d'une branche locale sur GitHub SANS son historique local (qui contient l'import du
# kit pro). Chaque appel ajoute un commit sur la branche locale `github-main` dont l'arbre est celui
# de <branche-source> ; `github-main` est poussée sur `origin/main`.
# Usage : sync-github.sh <dépôt> <branche-source> "<message>"
set -euo pipefail
repo=$1 src=$2 msg=$3
cd "$repo"
tree=$(git rev-parse "$src^{tree}")
if git rev-parse -q --verify github-main >/dev/null; then
  parent=$(git rev-parse github-main)
  [ "$(git rev-parse "$parent^{tree}")" = "$tree" ] && { echo "rien à publier"; exit 0; }
  commit=$(printf '%s\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n' "$msg" | git commit-tree "$tree" -p "$parent")
else
  commit=$(printf '%s\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n' "$msg" | git commit-tree "$tree")
fi
git update-ref refs/heads/github-main "$commit"
git push -q origin github-main:main
echo "publié $(git rev-parse --short "$commit") ($src)"
