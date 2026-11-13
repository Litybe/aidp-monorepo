# Benchmark scenarios

12 scenarios covering the full v4 surface. One YAML file per scenario; the `aidp-bench` runner consumes them.

| # | File | Category | Template | Target |
|---|---|---|---|---|
| 1 | `01-dev-bug-fix.yaml` | dev | dev (quick) | SQIPI-FAKE-1 |
| 2 | `02-dev-feature-single.yaml` | dev | dev (standard) | SQIPI-FAKE-2 |
| 3 | `03-dev-feature-multi.yaml` | dev | dev (standard) | SQIPI-FAKE-3 |
| 4 | `04-dev-correction-loop.yaml` | dev | dev (standard, forces 2 review iterations) | SQIPI-FAKE-4 |
| 5 | `05-study-dotnet.yaml` | study | study | "Should we adopt MediatR?" |
| 6 | `06-study-events.yaml` | study | study | "Map event flow of OrderService" |
| 7 | `07-ticket-epic-decompose.yaml` | ticket | ticket-create | epic SQIPI-EPIC-1 |
| 8 | `08-ticket-bug-create.yaml` | ticket | ticket-create | bug brief in markdown |
| 9 | `09-discovery-prd.yaml` | discovery | discovery | PRD path |
| 10 | `10-tech-doc-events.yaml` | tech-doc | tech-doc | OrderService |
| 11 | `11-func-doc-feature.yaml` | func-doc | func-doc | "Refund flow" |
| 12 | `12-audit-security.yaml` | audit | audit | OrderService path |

All scenarios run against `fixtures/sample-service/` with the Jira/Confluence/GitHub mock containers up. See `../README.md` for the harness setup.

Only scenario 01 is fleshed out as an example. The remaining 11 are scaffolds — port the `expected_outputs` shape from 01 when fleshing them out.
