---
name: chat-display-test
description: Use when testing what an AIDP chat can display. Gallery.
---

# Galerie de test du chat AIDP

But : afficher dans la session en cours un exemple de chaque élément que le chat sait montrer, pour que
l'utilisateur voie d'un coup d'œil ce qui marche. Le rendu se juge à l'œil : ne déclare jamais une entrée
bonne à sa place.

Argument facultatif : une ou plusieurs familles (`fichiers`, `web`, `medias`, `texte`, `cartes`, `unity`,
`unity-projet`, `unity-cite`, `outils`) ou un numéro. Sans argument : toutes les familles, dans cet ordre.
Pour un seul numéro : `galerie.py fichiers F3`.

Partout ci-dessous, `galerie.py` s'appelle par son chemin complet (`<dossier du skill>/scripts/galerie.py`) depuis
le dossier de la session, car il crée ses fichiers dans le dossier courant. Prends `python3` si `python` manque.

## Afficher

Pour chaque famille sauf `outils` :

1. Lance `python <dossier du skill>/scripts/galerie.py FAMILLE` depuis le dossier de la session. Il crée les
   fichiers de test dans `galerie-chat/` (ignoré par git) et écrit la galerie sur la sortie standard.
2. Recopie cette sortie **telle quelle** comme texte de ta réponse, hors de tout bloc de code : c'est ta
   réponse que le chat met en forme, pas la sortie de l'outil. Ne corrige ni les chemins, ni les lignes
   isolées, ni les lignes vides.

Enchaîne les familles demandées dans le même tour, une à la fois : le texte recopié s'écrit **avant** de lancer
le script de la famille suivante. Deux familles dans un même texte faussent le test, car le chat limite à 6
cartes `::unity` et à 3 assets cités par message.

Les familles `unity…` demandent une session ouverte dans un projet Unity enregistré dans AIDP ; ailleurs, le
script le dit.

## Outils

Ces éléments viennent d'appels réels. Fais-les dans l'ordre, un appel séparé par numéro, puis donne la liste avec
le résultat attendu.

| N° | À faire | Attendu |
|---|---|---|
| O1 | Une commande qui réussit : `echo bonjour` | Ligne repliée, point vert ; dépliée : commande, sortie, code 0 en vert |
| O2 | Une commande qui échoue : `ls dossier-absent` | Ligne rouge, toujours repliée |
| O3 | `galerie.py couleurs` | Sortie en couleurs, sans codes `[31m` visibles (Hermes retire les couleurs : texte simple) |
| O4 | `galerie.py long` | Sortie coupée, bouton « Afficher tout » |
| O5 | Lire puis modifier une ligne de `galerie-chat/app.js` avec l'outil d'édition | `+1 -1` sur la ligne, diff coloré une fois dépliée |
| O6 | Ouvrir `galerie-chat/sprite.png` avec l'outil de lecture d'image | `1 img` sur la ligne, vignette une fois dépliée |
| O7 | Une liste de 3 tâches, dont une terminée | Bloc « Plan » avec 1/3 |
| O8 | Un sous-agent léger qui répond « ok » | Ligne de sous-agent, puis son résultat ; tiroir « sous-agents » pendant qu'il tourne |
| O9 | Une commande en arrière-plan de 20 s | Tiroir « arrière-plan » pendant qu'elle tourne |
| O10 | Une question à choix unique, une à choix multiples et une libre, dans un seul formulaire | Formulaire complet, puis réponses affichées dans le fil |

O1 à O6 se suivent : le chat les regroupe en « N appels outils ». Un outil absent chez ce fournisseur se note
« non disponible », sans le remplacer.

## Recueillir le verdict

Demande avec l'outil de question, en réponse libre : « Quels numéros ne vont pas, et que vois-tu ? »
Puis, pour chaque numéro signalé, cherche la cause dans le code d'AIDP avant de proposer une correction
(skill `aidp-frontends-dev`). À la fin, depuis le même dossier : `galerie.py nettoyer`.

## Ce que la galerie ne montre pas

À citer dans le rapport plutôt que de le laisser croire testé : message de plus de 200 000 caractères, carte
d'erreur d'un tour échoué, demande de permission (fournisseurs non autonomes seulement), revue automatique
d'Hermes, squelette d'image en cours de génération (outil payant), rendu dans l'APK.

## Garder la galerie à jour

Un nouvel élément affichable dans le chat ajoute son entrée ici dans la même PR. Les types sont dans
`src/aidp-studio/src/pages/issue/markdown.tsx` (`Block`), `pages/issue/stream.ts` (lignes du fil) et
`pages/sessions/unityRefs.ts` (outils Unity). La galerie est `assets/galerie.md`.
