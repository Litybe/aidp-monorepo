"""Galerie de test du chat AIDP : crée les fichiers de test et écrit une famille sur la sortie standard.

Usage : galerie.py fichiers|web|medias|texte|cartes [NUMÉRO] | unity | unity-projet | unity-cite | couleurs | long | nettoyer
"""

import math
import os
import re
import shutil
import struct
import sys
import wave
import zlib
from pathlib import Path

ICI = Path(__file__).resolve().parent.parent
DOSSIER = Path.cwd() / "galerie-chat"
HERMES = Path(os.environ.get("HERMES_HOME") or Path(os.environ.get("LOCALAPPDATA", Path.home())) / "hermes")
HORS_PROJET = HERMES / "cache" / "scratch" / "galerie-chat" / "hors-projet.html"

PAGE = """<!doctype html><html lang="fr"><meta charset="utf-8"><title>{titre}</title>
<link rel="stylesheet" href="style.css">
<style>body{{font-family:system-ui;padding:24px;background:#fff;color:#222}}html:target,body.sombre{{background:#1b1b1b;color:#eee}}</style>
<h1>{titre}</h1><p id="etat">Script bloqué</p>{corps}
<script>document.getElementById('etat').textContent='Script actif';if(location.hash==='#sombre')document.body.className='sombre'</script></html>
"""

TEXTES = {
    ".gitignore": "*\n",
    "page.html": PAGE.format(titre="Page de test", corps="<p class='css'>Vert si la feuille de style voisine est chargée.</p>"),
    "page2.html": PAGE.format(titre="Deuxième page", corps=""),
    "interactif.html": PAGE.format(titre="Aperçu direct", corps="<button data-hermes-send='Bonjour depuis la page'>Écrire dans le chat</button>"),
    "dessin.svg": '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120"><circle cx="60" cy="60" r="50" fill="#f59e0b"/></svg>\n',
    "style.css": ".css { color: green; }\n",
    "app.js": "const message = 'avant'\nconsole.log(message)\n",
    "outil.ts": "export function double(n: number): number {\n  // lignes 2 et 3\n  return n * 2\n}\n",
    "Bouton.tsx": "export const Bouton = () => <button>Test</button>\n",
    "index.php": "<?php\necho 'bonjour';\n",
    "donnees.json": '{ "ok": true }\n',
    "notes.txt": "Fichier texte de la galerie.\n",
}


def png(chemin: Path) -> None:
    """Un visage de 16 x 16 pixels : flou visible si l'agrandissement lisse l'image."""
    motif = ["................", "....########....", "..##oooooooo##..", ".#oooooooooooo#.", ".#oo##oooo##oo#.", "#ooo##oooo##ooo#", "#oooooooooooooo#", "#oooooooooooooo#",
             "#oo#oooooooo#oo#", "#ooo#oooooo#ooo#", ".#ooo######ooo#.", ".#oooooooooooo#.", "..##oooooooo##..", "....########....", "................", "................"]
    couleurs = {".": (0, 0, 0, 0), "#": (60, 40, 20, 255), "o": (250, 190, 60, 255)}
    lignes = b"".join(b"\0" + b"".join(bytes(couleurs[c]) for c in ligne) for ligne in motif)

    def bloc(nom: bytes, corps: bytes) -> bytes:
        return struct.pack(">I", len(corps)) + nom + corps + struct.pack(">I", zlib.crc32(nom + corps))

    entete = struct.pack(">IIBBBBB", 16, 16, 8, 6, 0, 0, 0)
    chemin.write_bytes(b"\x89PNG\r\n\x1a\n" + bloc(b"IHDR", entete) + bloc(b"IDAT", zlib.compress(lignes)) + bloc(b"IEND", b""))


def gif(chemin: Path) -> None:
    """Deux images d'un pixel, orange puis bleu, sur un écran de 1 x 1 que le chat agrandit."""
    image = b"\x21\xf9\x04\x00\x32\x00\x00\x00" + b"\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02"
    chemin.write_bytes(b"GIF89a\x01\x00\x01\x00\x80\x00\x00" + bytes((245, 158, 11, 59, 130, 246)) + b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x00\x00\x00"
                       + image + b"\x44\x01\x00" + image + b"\x4c\x01\x00" + b"\x3b")


def wav(chemin: Path) -> None:
    with wave.open(str(chemin), "wb") as son:
        son.setnchannels(1)
        son.setsampwidth(2)
        son.setframerate(22050)
        son.writeframes(b"".join(struct.pack("<h", int(9000 * math.sin(2 * math.pi * 440 * i / 22050))) for i in range(22050)))


def preparer() -> dict[str, str]:
    DOSSIER.mkdir(exist_ok=True)
    for nom, texte in TEXTES.items():
        (DOSSIER / nom).write_text(texte, encoding="utf-8")
    png(DOSSIER / "sprite.png")
    gif(DOSSIER / "anime.gif")
    wav(DOSSIER / "bip.wav")
    shutil.copyfile(ICI / "assets" / "mire.mp4", DOSSIER / "mire.mp4")
    HORS_PROJET.parent.mkdir(parents=True, exist_ok=True)
    HORS_PROJET.write_text(PAGE.format(titre="Page hors du projet", corps=""), encoding="utf-8")
    dossier = DOSSIER.as_posix()
    long = "\n".join(["// src/long.ts", *(f"export const ligne{n} = {n}" for n in range(1, 60))])
    return {
        "DIR": dossier,
        "DIR_WIN": str(DOSSIER),
        "HORS_PROJET": str(HORS_PROJET),
        "CODE_LONG": f"```ts\n{long}\n```",
    }


def unity() -> str:
    """Les outils de la page Unity, sur de vrais assets du projet."""
    racine = Path.cwd() / "Assets"
    if not racine.is_dir():
        return "### Unity\n\nNon testé : cette session n'est pas dans un projet Unity (pas de dossier `Assets`)."

    voulus = {".prefab": "prefab", ".png": "light", ".anim": "anim", ".controller": "animator", ".wav": "audio"}
    trouves: dict[str, str] = {}
    for dossier, _, fichiers in os.walk(racine):
        for nom in fichiers:
            outil = voulus.get(Path(nom).suffix.lower())
            chemin = (Path(dossier) / nom).relative_to(Path.cwd()).as_posix()
            if outil and outil not in trouves and " " not in chemin:
                trouves[outil] = chemin
        if len(trouves) == len(voulus):
            break
    lignes = ["### Unity : assets", ""]
    noms = {"prefab": "Prefab", "light": "Sprite (Light Lab)", "anim": "Animation", "animator": "Animator", "audio": "Son"}
    for numero, (outil, nom) in enumerate(noms.items(), 1):
        lignes += [f"**U{numero}. {nom}.** Attendu : carte ouverte sur l'asset, bouton « Unity ↗ » vers la page Unity.", ""]
        lignes += [f'::unity{{tool="{outil}" path="{trouves[outil]}"}}' if outil in trouves else "Non testé : aucun asset de ce type dans le projet.", ""]
    return "\n".join(lignes).rstrip()


def unity_projet() -> str:
    if not (Path.cwd() / "Assets").is_dir():
        return unity()
    outils = {"data": "Données (ScriptableObjects)", "health": "Santé du projet", "scenes": "Scènes", "palette": "Palette", "build": "Build", "ops": "Opérations"}
    lignes = ["### Unity : projet", ""]
    for numero, (outil, nom) in enumerate(outils.items(), 6):
        lignes += [f"**U{numero}. {nom}.** Attendu : l'onglet de la page Unity, dans la carte.", "", f'::unity{{tool="{outil}"}}', ""]
    return "\n".join(lignes).rstrip()


def unity_cite() -> str:
    if not (Path.cwd() / "Assets").is_dir():
        return unity()
    chemin = next((p.relative_to(Path.cwd()).as_posix() for p in (Path.cwd() / "Assets").rglob("*.prefab") if " " not in str(p)), None)
    if chemin is None:
        return "Non testé : aucun prefab dans le projet."
    return f"**U12. Asset simplement cité.** Attendu : une carte repliée sous le message, avec « Afficher ici ».\n\nLe prefab `{chemin}` est prêt."


UNITY = {"unity": unity, "unity-projet": unity_projet, "unity-cite": unity_cite}


def famille(nom: str, numero: str | None) -> str:
    valeurs = preparer()
    galerie = (ICI / "assets" / "galerie.md").read_text(encoding="utf-8")
    sections = dict(re.findall(r"<!-- (\w+) -->\n(.*?)(?=\n<!-- |\Z)", galerie, re.S))
    if nom not in sections:
        sys.exit(__doc__)
    texte = re.sub(r"\{\{(\w+)\}\}", lambda trouve: valeurs[trouve[1]], sections[nom]).strip()
    if numero is None:
        return texte
    entree = re.search(rf"^\*\*{re.escape(numero.upper())}\. .*?(?=^\*\*[A-Z]\d+\. |\Z)", texte, re.S | re.M)
    return entree[0].strip() if entree else sys.exit(f"entrée inconnue : {numero}")


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    quoi = sys.argv[1] if len(sys.argv) > 1 else ""
    if quoi == "nettoyer":
        shutil.rmtree(DOSSIER, ignore_errors=True)
        shutil.rmtree(HORS_PROJET.parent, ignore_errors=True)
    elif quoi == "couleurs":
        print("\x1b[31mrouge\x1b[0m \x1b[32mvert\x1b[0m \x1b[33mjaune\x1b[0m \x1b[1mgras\x1b[0m")
    elif quoi == "long":
        print("\n".join(f"ligne {n} de la sortie longue" for n in range(1, 401)))
    elif quoi in UNITY:
        print(UNITY[quoi]())
    else:
        print(famille(quoi, sys.argv[2] if len(sys.argv) > 2 else None))


if __name__ == "__main__":
    main()
