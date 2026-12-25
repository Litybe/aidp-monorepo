<!-- fichiers -->
### Fichiers locaux

**F1. Page HTML entre backticks.** Attendu : chemin cliquable qui ouvre l'onglet Navigateur, et une carte « Page HTML ».

`{{DIR_WIN}}\page.html`

**F2. Lien `file:///` avec un fragment.** Attendu : la page s'ouvre avec le fond sombre.

[Page en thème sombre](file:///{{DIR}}/page.html#sombre)

**F3. Chemin écrit sans mise en forme.** Attendu : cliquable, sans le point final.

La page est ici : {{DIR}}/page2.html.

**F4. Aperçu direct.** Attendu : page affichée sous cette ligne, à sa hauteur, texte « Script actif » visible. Son bouton écrit « Bonjour depuis la page » dans la zone de saisie, sans envoyer.

::preview{file="{{DIR}}/interactif.html"}

**F5. Image SVG.** Attendu : carte « Image SVG », un disque orange.

MEDIA:{{DIR}}/dessin.svg

**F6. Sources web.** Attendu : chaque chemin ouvre son contenu dans le panneau de droite.

- CSS : `{{DIR}}/style.css`
- JavaScript : `{{DIR}}/app.js`
- TypeScript, avec des lignes : `galerie-chat/outil.ts:2-3`
- React : `galerie-chat/Bouton.tsx`
- PHP : `{{DIR}}/index.php`
- JSON : `{{DIR}}/donnees.json`

**F7. Page hors du projet, dans le dossier temporaire d'Hermes.** Attendu : comme F1.

`{{HORS_PROJET}}`

**F8. Fichier absent.** Attendu : message « Fichier introuvable », pas de page blanche.

`{{DIR}}/absent.html`

**F9. Barre d'adresse.** Copier ce chemin dans l'onglet Navigateur, puis Entrée. Attendu : la page, pas une recherche Google.

```
{{DIR_WIN}}\page.html
```

**F10. Ce qui doit rester du texte.** Attendu : rien de cliquable ici : `npm run build.js`, `src/**/*.ts`, `package.json`.

<!-- web -->
### Liens web

**W1. Lien.** Attendu : s'ouvre dans l'onglet Navigateur ; Ctrl+clic, dans le navigateur du PC. [Documentation Unity](https://docs.unity3d.com/)

**W2. Adresse nue.** Attendu : cliquable, sans la virgule. Voir https://example.com/, puis la suite.

**W3. Adresse locale http.** Attendu : du JSON avec `"ok":true`. http://127.0.0.1:3001/api/health

**W4. Pull request GitHub.** Attendu : pastille `Litybe/aidp-monorepo#307`, son titre au survol. https://github.com/Litybe/aidp-monorepo/pull/307

**W5. Issue GitHub.** Attendu : pastille, « Issue GitHub » au survol. https://github.com/Litybe/aidp-monorepo/issues/1

**W6. Ticket Linear (adresse fictive).** Attendu : pastille `DEMO-1`. https://linear.app/demo/issue/DEMO-1

**W7. YouTube.** Attendu : carte, puis lecteur après « Charger l'aperçu ».

https://www.youtube.com/watch?v=jNQXAC9IVRw

**W8. Spotify.** Attendu : carte, puis lecteur après « Charger l'aperçu ».

https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC

**W9. X.** Attendu : carte avec « Ouvrir sur X ».

https://x.com/jack/status/20

**W10. Instagram (adresse fictive).** Attendu : carte avec « Ouvrir sur Instagram ».

https://www.instagram.com/p/DEMO1234567/

**W11. Image distante.** Attendu : vignette, plein écran au clic.

![Logo GitHub](https://github.githubassets.com/images/modules/logos_page/GitHub-Mark.png)

<!-- medias -->
### Médias

**M1. Image en pixel art.** Attendu : vignette nette, sans flou, plein écran au clic.

MEDIA:{{DIR}}/sprite.png

**M2. GIF.** Attendu : l'image clignote entre deux couleurs.

MEDIA:{{DIR}}/anime.gif

**M3. Audio.** Attendu : lecteur avec vitesses, un bip d'une seconde.

MEDIA:{{DIR}}/bip.wav

**M4. Vidéo.** Attendu : lecteur vidéo, une mire animée.

MEDIA:{{DIR}}/mire.mp4

**M5. Fichier quelconque.** Attendu : carte avec Aperçu, Révéler et téléchargement.

MEDIA:{{DIR}}/notes.txt

**M6. Dossier.** Attendu : carte « Dossier », Révéler ouvre l'Explorateur.

MEDIA:{{DIR}}/

<!-- texte -->
### Texte mis en forme

**T1. Styles.** Attendu : **gras**, *italique*, ***les deux***, ~~barré~~, `code`, <kbd>Ctrl</kbd>, <mark>surligné</mark>, x<sup>2</sup>, H<sub>2</sub>O.

**T2. Liste, liste numérotée et tâches.**

- une puce
- une autre

1. premier
2. deuxième

- [x] tâche faite
- [ ] tâche à faire

**T3. Citation.**

> Une citation, avec un trait à gauche.

**T4. Encadrés.** Attendu : cinq encadrés de couleurs différentes.

> [!NOTE]
> Note

> [!TIP]
> Astuce

> [!IMPORTANT]
> Important

> [!WARNING]
> Attention

> [!CAUTION]
> Danger

**T5. Tableau.** Attendu : nombres alignés à droite, lien cliquable dans la cellule.

| Fichier | Taille |
|:---|---:|
| `{{DIR}}/style.css` | 12 |
| notes | 3 400 |

**T6. Bloc dépliable.**

<details><summary>Cliquer pour ouvrir</summary>Contenu caché.</details>

**T7. Formules.** Attendu : $E = mc^2$ dans la phrase, puis une formule centrée ; « 5 $ et 10 $ » reste du texte.

$$\int_0^1 x^2\,dx = \frac{1}{3}$$

**T8. Diagramme Mermaid.** Attendu : un schéma, pas du code.

```mermaid
flowchart LR
  A[Agent] --> B[Chat] --> C[Navigateur]
```

**T9. Dessin SVG dans le message.** Attendu : un carré bleu.

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80"><rect width="80" height="80" rx="12" fill="#3b82f6"/></svg>
```

**T10. Code court.** Attendu : couleurs, étiquette `ts`, bouton de copie.

```ts
export const double = (n: number): number => n * 2
```

**T11. Commande.** Attendu : dans Desk, un bouton « Exécuter » qui la lance dans l'onglet Terminal.

```bash
echo "bonjour depuis le chat"
```

**T12. Code long.** Attendu : carte repliée nommée « src/long.ts », avec Ouvrir, Copier et Télécharger.

{{CODE_LONG}}

<!-- cartes -->
### Cartes AIDP

**C1. Thème.** Attendu : Sombre et Clair changent toute l'application.

::theme

**C2. Connexions.** Attendu : bouton vers les paramètres.

::connections
