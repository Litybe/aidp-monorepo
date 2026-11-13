# Lancer le benchmark v3 vs v4

## Prérequis

- **Rust toolchain** (msvc) — celui-là même qui a buildé les .exe v3.
- **Claude Code CLI** (`claude` dans le PATH) — le runner spawn `claude -p "..."`.
- **Authentification Anthropic** déjà configurée pour Claude Code.
- v3 fonctionnel (`/run-pipeline-v3` testé une fois auparavant).
- ~10–15 $ de budget tokens (72 runs : 12 scénarios × 2 versions × 3 répétitions).

Aucune dépendance Docker, aucun Atlassian/GitHub réel — tout passe par le mock HTTP local.

## Build

Depuis **PowerShell** (pas Git-Bash, car `link.exe` MSVC doit être prioritaire) :

```powershell
cd C:\Users\a.vuk-ext\.claude\skills\ai-dev-pipeline-v7\rust
cargo build --release
```

Produit deux binaires :
- `target\release\aidp.exe` → helper unique multi-commande
- `target\release\aidp-bench.exe` → runner du benchmark

Mets le dossier `target\release\` dans ton `PATH`, ou exporte `AIDP_BIN` et `AIDP_BENCH_BIN` :

```powershell
$env:AIDP_BIN = "C:\Users\a.vuk-ext\.claude\skills\ai-dev-pipeline-v7\rust\target\release\aidp.exe"
$env:AIDP_BENCH_BIN = "C:\Users\a.vuk-ext\.claude\skills\ai-dev-pipeline-v7\rust\target\release\aidp-bench.exe"
```

## Smoke test (pas de tokens dépensés)

```powershell
# (1) Validate la mécanique sur 1 scénario (dry-run, pas de claude appelé)
aidp-bench run --versions v3,v4 --scenarios 01-dev-bug-fix --repeats 1 --dry-run

# (2) Vérifie que le mock démarre
aidp mock --addr 127.0.0.1:8765 --data .\benchmark\fixtures\mocks
# (dans un autre shell)
curl http://127.0.0.1:8765/__state
```

Si ces deux commandes passent, le harnais est OK.

## Run réel — 1 scénario × 1 version × 1 répétition (≈ 0.50 $)

```powershell
cd C:\Users\a.vuk-ext\.claude\skills\ai-dev-pipeline-v7
aidp-bench run --versions v4 --scenarios 01-dev-bug-fix --repeats 1
```

Inspecte `benchmark/results/<date>/report.md`.

## Run complet — 12 × 2 × 3 = 72 runs (≈ 5–15 $)

```powershell
cd C:\Users\a.vuk-ext\.claude\skills\ai-dev-pipeline-v7
aidp-bench run --versions v3,v4 --scenarios all --repeats 3
```

Sortie : `benchmark/results/<date>/`
- `raw.json` — métriques brutes par run
- `aggregated.json` — agrégats par version et par (scénario,version)
- `report.md` — rapport markdown final avec deltas v3 → v4

## Run partiel par catégorie

```powershell
# Juste les dev
aidp-bench run --versions v3,v4 --scenarios 01-dev-bug-fix,02-dev-feature-single,03-dev-feature-multi,04-dev-correction-loop --repeats 3

# Juste les docs
aidp-bench run --versions v3,v4 --scenarios 10-tech-doc-events,11-func-doc-feature --repeats 3
```

## Juge qualité (LLM blind, séparé)

Après un run, pour scorer la qualité comparative :

```powershell
$RUN_A = ".\benchmark\results\<date>\01-dev-bug-fix-v3-0"
$RUN_B = ".\benchmark\results\<date>\01-dev-bug-fix-v4-0"
aidp-bench judge --run-a $RUN_A --run-b $RUN_B --scenario .\benchmark\scenarios\01-dev-bug-fix.yaml
```

Le juge est un appel `claude -p` qui charge le skill `aidp-bench-judge` et renvoie `judge.json` (4 axes 1-5).

## Tu n'as PAS besoin de te déplacer dans un dossier spécifique

Les chemins des scénarios et fixtures sont relatifs au CWD si tu es dans `ai-dev-pipeline-v7/`, sinon utilise `--scenarios-dir` et `--fixture` absolus :

```powershell
aidp-bench run `
  --versions v3,v4 --scenarios all --repeats 3 `
  --scenarios-dir C:\Users\a.vuk-ext\.claude\skills\ai-dev-pipeline-v7\benchmark\scenarios `
  --fixture C:\Users\a.vuk-ext\.claude\skills\ai-dev-pipeline-v7\benchmark\fixtures\sample-service `
  --out C:\Users\a.vuk-ext\.claude\skills\ai-dev-pipeline-v7\benchmark\results
```

## Lecture du rapport

`report.md` contient :
- Tableau **Aggregate by version** : médianes/moyennes par v3, v4.
- Tableau **Per scenario × version** : détail par scénario.
- Section **v3 → v4 deltas** : pourcentage de gain (négatif = v4 mieux).

Cibles à atteindre selon `kpis.md` :
- Tokens médian : −40 %
- Wall-clock médian : −20 %
- API calls médian : −25 %
- Scope violations : 0
- Failure rate v4 ≤ v3

## Si ça casse

| Symptôme | Cause probable | Fix |
|---|---|---|
| `bind 127.0.0.1:<port>` failed | port collision | Le runner choisit des ports éphémères ; relance |
| `claude exited 1: …` | Claude Code en pause d'auth ou plan exhausted | Vérifie `claude doctor` |
| Tous les v4 runs en `failure` | helpers `aidp` indisponibles | Vérifie `aidp --version` |
| Métriques tokens à 0 | `--output-format` incompatible avec ta version Claude Code | Mets à jour Claude Code, ou utilise `--output-format json` (parser à adapter dans `parse_transcript`) |

## Limitations connues

- Le shim `aidp` dispatche vers les .exe v3 pour l'instant. Le gain "1 binaire vs 17" du KPI consolidation ne se mesure pas tant que les helpers ne sont pas portés natifs (cf. `crates/aidp-core/src/*.rs` du dépôt aidp — TODO).
- Le mock Jira/Confluence/GitHub couvre les endpoints essentiels mais pas tous (pas d'attachments, pas de webhook GitHub Actions).
- Le runner ne parallélise pas les runs (séquentiel pour isolation).
- Pas de variance stat (Mann-Whitney U) calculée — à ajouter dans `aggregate()` si besoin.
