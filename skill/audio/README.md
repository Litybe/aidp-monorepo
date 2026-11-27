# Audio composé par code

Musique et effets sonores du jeu, gratuits et locaux : Claude écrit un script Python qui compose ou synthétise le son, `aidp_audio.py` le rend en WAV ou MP3 et le mesure. Pas de service payant, pas de GPU. Utilisé par le pipeline `audio-produce` (agents `audio-director`, `audio-producer`).

## Installation (une fois par machine)

```powershell
python -m pip install soundfile==0.14.0 mido==1.3.3
python -m pip install --no-deps tinysoundfont==0.3.7
```

SoundFont : GeneralUser GS (licence : usage libre, commercial compris), dans `~/.aidp/soundfonts/GeneralUser-GS.sf2` (hors git), téléchargée depuis `https://github.com/mrbumpy409/GeneralUser-GS/raw/main/GeneralUser-GS.sf2`. Autre chemin : variable `AIDP_SOUNDFONT`. numpy et scipy sont requis.

## API (`import aidp_audio as A`, après `sys.path.insert(0, "D:/AIDP/skill/audio")`)

- Musique, `A.Score(bpm)` : `program(ch, preset, drums=False)` (preset General MIDI 0-127, canal 9 = batterie, `drums=True`), `note(ch, beat, beats, pitch, vel)` (temps en noires, pitch MIDI, 60 = do4), `cc(ch, beat, cc, value)` (7 volume, 10 pan, 11 expression, 91 réverb), `render(seconds, gain_db)` : stéréo float32 à 48 kHz.
- Synthèse : `seed(n)` (puis `A.rng` pour l'aléatoire), `t_axis`, `noise(sec, "white"|"pink"|"brown")`, `filt(x, kind, freq, circular=)`, `env_ad`, `sweep(sec, f0, f1, curve)`, `pan(mono, p)`, `place(buf, clip, at_s, loop=True)`, `reverb`, `circular_reverb`.
- Sortie et mesures : `normalize(x, peak_db)`, `write(path, x)` (`.mp3` = MPEG layer III, sinon WAV PCM 16 bits), `measure(path, loop_start, loop_end)`, `mp3_offset(wav, mp3_path)`, `report(obj)`. En ligne de commande : `python aidp_audio.py measure <fichier> [loop_start loop_end]`.

## Règles

- Boucle musicale : le fichier contient intro + corps + corps ; `loop_start` = début du second corps, `loop_end` = sa fin (le début du second corps porte déjà les queues de notes du premier, le raccord est donc exact). Points en secondes, décalés de `mp3_offset` après l'encodage, puis vérifiés par `measure` sur le MP3 relu : `loop_seam_jump` doit rester de l'ordre de `loop_seam_typical_step`.
- Ambiance ou SFX en boucle : tout ce qui s'étend dans le temps est circulaire (`filt(..., circular=True)`, `place(..., loop=True)`, `circular_reverb`, LFO dont la période divise la durée).
- Instruments absents du General MIDI (vielle, voix chuchotée...) : le plus proche (cornemuse ou violon, voix « oohs »), noté en hypothèse.
- Seuls les fichiers audio vont dans le projet Unity ; le script de composition reste dans le dossier du stage.

`examples/` : `mus_02_ambient.py` (boucle musicale, 92 bpm) et `amb_b1.py` (ambiance de 30 s).
