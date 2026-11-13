# P1 — restes à traiter dans D:\AIDP\src\aidp (passe finale)

Relevés par les sous-agents skill et docs, à vérifier dans le code avant d'agir.

## Flows et templates disparus du skill
1. `DEFAULT_FLOW = "ticket-delivery"` (`crates/aidp-gateway/src/flows/mod.rs`) : le skill n'a plus que `perso-delivery`. Passer le défaut à `perso-delivery`.
2. Seul un run nommé `ticket-delivery` met à jour le statut du ticket local (acteur `flow`) : rendre ce lien indépendant du nom du flow (tout flow lancé pour un ticket), ou le documenter pour P3.
3. `pr_comments_send.rs` lance le template `pr-comments`, supprimé du skill : retirer la route « envoyer des commentaires de PR à un run » ou la rediriger vers la recette `gh pr-fix`.
4. Automation par défaut « Étude puis dev » (template `study`, supprimé) : retirer ce seed.
5. `GRAPHIFY_CONTEXT_SKILL` (`crates/aidp-core/src/skills.rs` ou voisin) retire `graphify-context` sans graphe : les templates déclarent maintenant `graphify`.
6. `fixtures/skill/SKILL.md:66` pointe vers `docs/loc-49-jira-mock-hang.md`, supprimé.

## Code mort laissé par les retraits
7. Verbe CLI `aidp gateway probe-ci` : sa route `/api/ci/probe` n'existe plus.
8. Signaux d'attention `ci_red` / `sonar_red`, type `CiSignal` (inbox, automations, squad_prs) : jamais alimentés. Retirer les signaux CI de l'attention et de l'inbox (garder squads et inbox de PR).
9. `crates/aidp-integrations/src/net.rs` : agents réseau Jira, Sonar, Confluence, Teams.
10. En-tête de doc de `crates/aidp-integrations/src/mock.rs` : cite encore Jira, Confluence, Teams.
11. GitHub Actions (l'utilisateur n'en a pas) : verbes `gh run-list`, `run-jobs`, `run-log`, `workflow-run`, `run-rerun`, routes `/api/prs/ci/rerun|dispatch` ; capacité `manualEnvironmentApproval` ; champ santé `ciAutopilotHooks` et check doctor `ci_autopilot_hooks`.
12. Équipe squad par défaut `betclicgroup/fraud-experience-squad` (nom de l'employeur) : défaut vide.

## Relevés par le sous-agent providers
13. Restes de la revue Copilot des PR (pas du provider) : constantes `COPILOT_*` mortes dans `crates/aidp-gateway/src/models/constants/flow_probes.rs`, `crates/aidp-integrations/src/gh_flow.rs` (s'il ne sert plus), bloc `copilot` de `schema/flow-repo.schema.json`, test `aidp-cli it_flow_actions::copilot_review_twice_requests_once` (appelle `aidp gh copilot-review`, retiré), snapshot `gh_help`, flows de `fixtures/skill`.
14. `docs/gateway-api.md` lignes ~83-84 et ~537-544 : décrivent encore `provider: "codex"` / `"copilot"`.
15. Le test de budget de temps `squad_prs::tests::cached_get_and_filtering_of_200_prs_stays_under_budget` est sensible à la charge machine (1 échec sur 2 passages, vert seul) : à surveiller, pas à supprimer.
